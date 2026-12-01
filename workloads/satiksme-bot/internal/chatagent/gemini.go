package chatagent

import (
	"bytes"
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"math/rand/v2"
	"net"
	"net/http"
	"net/url"
	"os"
	"sort"
	"strconv"
	"strings"
	"sync"
	"sync/atomic"
	"time"
)

var ErrDailyQuota = errors.New("daily quota exhausted")
var ErrProviderUnavailable = errors.New("provider unavailable")

type requestCounterKey struct{}

func WithRequestCounter(ctx context.Context, count *atomic.Int64) context.Context {
	return context.WithValue(ctx, requestCounterKey{}, count)
}

type Gemini struct {
	Key, Model, BaseURL          string
	Client                       *http.Client
	Gap, Timeout                 time.Duration
	Verbose, Prompted            bool
	mu, paceMu                   sync.Mutex
	next                         time.Time
	Requests, Tokens, RateLimits int
	durations                    []time.Duration
}

func (g *Gemini) Latencies() (time.Duration, time.Duration) {
	g.mu.Lock()
	defer g.mu.Unlock()
	if len(g.durations) == 0 {
		return 0, 0
	}
	values := append([]time.Duration(nil), g.durations...)
	sort.Slice(values, func(i, j int) bool { return values[i] < values[j] })
	return values[len(values)/2], values[len(values)-1]
}
func (g *Gemini) wait(ctx context.Context, delay time.Duration) error {
	if delay > 0 {
		timer := time.NewTimer(delay)
		defer timer.Stop()
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-timer.C:
		}
	}
	g.paceMu.Lock()
	defer g.paceMu.Unlock()
	delay = 0
	gap := g.Gap
	if gap == 0 {
		gap = 2500 * time.Millisecond
	}
	if delay < time.Until(g.next) {
		delay = time.Until(g.next)
	}
	if g.Verbose {
		fmt.Fprintf(os.Stderr, "pacer wait=%s\n", delay)
	}
	if delay > 0 {
		t := time.NewTimer(delay)
		defer t.Stop()
		select {
		case <-ctx.Done():
			return ctx.Err()
		case <-t.C:
		}
	}
	g.next = time.Now().Add(gap)
	return nil
}
func retryDelay(attempt int, header string) time.Duration {
	delays := []time.Duration{2, 4, 8, 16, 30, 30}
	delay := delays[min(attempt, len(delays)-1)]*time.Second + time.Duration(rand.IntN(500))*time.Millisecond
	if seconds, e := strconv.Atoi(header); e == nil && seconds >= 0 {
		return time.Duration(seconds) * time.Second
	}
	if at, e := http.ParseTime(header); e == nil && time.Until(at) > 0 {
		return time.Until(at)
	}
	return delay
}
func declaration(name, description string, props map[string]any, required ...string) map[string]any {
	return map[string]any{"name": name, "description": description, "parameters": map[string]any{"type": "OBJECT", "properties": props, "required": required}}
}
func str() map[string]string { return map[string]string{"type": "STRING"} }
func (g *Gemini) Next(ctx context.Context, messages []Message) (Call, error) {
	contents := []any{}
	for _, m := range messages {
		if len(m.Raw) > 0 {
			contents = append(contents, m.Raw)
			continue
		}
		var part any
		switch {
		case m.Call != nil && g.Prompted:
			calls := m.Call.Calls
			if len(calls) == 0 {
				calls = []Call{*m.Call}
			}
			encoded, _ := json.Marshal(map[string]any{"tool": calls[0].Name, "args": calls[0].Args})
			part = map[string]any{"text": string(encoded)}
		case m.Call != nil:
			var args any
			if err := json.Unmarshal(m.Call.Args, &args); err != nil {
				return Call{}, err
			}
			part = map[string]any{"functionCall": map[string]any{"name": m.Call.Name, "args": args}}
		case m.Role == "tool" && g.Prompted:
			encoded, _ := json.Marshal(map[string]any{"tool": m.Text, "result": m.Result})
			part = map[string]any{"text": string(encoded)}
			if len(contents) > 0 {
				if previous, ok := contents[len(contents)-1].(map[string]any); ok && previous["role"] == "user" {
					previous["parts"] = append(previous["parts"].([]any), part)
					continue
				}
			}
		case m.Role == "tool":
			result := map[string]any{"places": m.Result}
			if object, ok := m.Result.(map[string]any); ok {
				result = object
			}
			response := map[string]any{"name": m.Text, "response": result}
			if m.ID != "" {
				response["id"] = m.ID
			}
			part = map[string]any{"functionResponse": response}
			if len(contents) > 0 {
				if previous, ok := contents[len(contents)-1].(map[string]any); ok && previous["role"] == "user" {
					previous["parts"] = append(previous["parts"].([]any), part)
					continue
				}
			}
		default:
			part = map[string]any{"text": m.Text}
		}
		role := m.Role
		if role == "tool" {
			role = "user"
		}
		contents = append(contents, map[string]any{"role": role, "parts": []any{part}})
	}
	declarations := []any{declaration("search_places", "Search local place names", map[string]any{"text": str()}, "text"), declaration("stops_on_route", "List stops on a route", map[string]any{"route": str(), "mode": str()}, "route", "mode"), declaration("open_incidents", "List open incidents", map[string]any{}), declaration("submit", "Finish the analysis", map[string]any{"kind": map[string]any{"type": "STRING", "enum": []string{"present", "clear", "none"}}, "now": map[string]string{"type": "BOOLEAN"}, "place_id": str(), "evidence": str()}, "kind", "now", "evidence")}
	requestBody := map[string]any{"systemInstruction": map[string]any{"parts": []any{map[string]string{"text": SystemPrompt}}}, "contents": contents, "tools": []any{map[string]any{"functionDeclarations": declarations}}}
	if g.Prompted {
		definitions, _ := json.Marshal(declarations)
		requestBody["systemInstruction"] = map[string]any{"parts": []any{map[string]string{"text": SystemPrompt + "\nAvailable tools: " + string(definitions) + `
Reply with exactly one JSON object per turn: {"tool":"name","args":{}} or {"calls":[{"tool":"name","args":{}}]} for up to four calls. Do not include other text.`}}}
		delete(requestBody, "tools")
	}
	body, err := json.Marshal(requestBody)
	if err != nil {
		return Call{}, err
	}
	base := g.BaseURL
	if base == "" {
		base = "https://generativelanguage.googleapis.com/v1beta"
	}
	endpoint := strings.TrimRight(base, "/") + "/models/" + url.PathEscape(g.Model) + ":generateContent"
	client := g.Client
	if client == nil {
		client = http.DefaultClient
	}
	var delay time.Duration
	for attempt := 0; attempt < 7; attempt++ {
		if err := g.wait(ctx, delay); err != nil {
			return Call{}, ErrProviderUnavailable
		}
		timeout := g.Timeout
		if timeout <= 0 {
			timeout = 90 * time.Second
		}
		requestCtx, cancel := context.WithTimeout(ctx, timeout)
		req, err := http.NewRequestWithContext(requestCtx, http.MethodPost, endpoint, bytes.NewReader(body))
		if err != nil {
			cancel()
			return Call{}, err
		}
		req.Header.Set("Content-Type", "application/json")
		req.Header.Set("x-goog-api-key", g.Key)
		g.mu.Lock()
		g.Requests++
		g.mu.Unlock()
		if counter, ok := ctx.Value(requestCounterKey{}).(*atomic.Int64); ok {
			counter.Add(1)
		}
		started := time.Now()
		resp, err := client.Do(req)
		elapsed := time.Since(started)
		g.mu.Lock()
		g.durations = append(g.durations, elapsed)
		g.mu.Unlock()
		if err != nil {
			cancel()
			if g.Verbose {
				fmt.Fprintf(os.Stderr, "turn=%d request error elapsed=%s\n", (len(messages)+1)/2, elapsed)
			}
			if ctx.Err() != nil {
				return Call{}, ErrProviderUnavailable
			}
			delay = retryDelay(attempt, "")
			continue
		}
		data, readErr := io.ReadAll(io.LimitReader(resp.Body, 2<<20))
		resp.Body.Close()
		cancel()
		var meta struct {
			Error      struct{ Status, Message string } `json:"error"`
			Candidates []struct {
				FinishReason string `json:"finishReason"`
				Content      struct {
					Parts []struct {
						Text         string          `json:"text"`
						FunctionCall json.RawMessage `json:"functionCall"`
					} `json:"parts"`
				} `json:"content"`
			} `json:"candidates"`
			Usage struct {
				Total int `json:"totalTokenCount"`
			} `json:"usageMetadata"`
		}
		_ = json.Unmarshal(data, &meta)
		finish, kind := "", "none"
		for _, c := range meta.Candidates {
			finish = c.FinishReason
			for _, p := range c.Content.Parts {
				if p.Text != "" {
					kind = "text"
				}
				if len(p.FunctionCall) > 0 {
					kind = "function_call"
				}
			}
		}
		if g.Verbose {
			fmt.Fprintf(os.Stderr, "turn=%d http=%d elapsed=%s finish=%s response=%s tokens=%d", (len(messages)+1)/2, resp.StatusCode, elapsed.Round(time.Millisecond), finish, kind, meta.Usage.Total)
			if resp.StatusCode < 200 || resp.StatusCode >= 300 {
				fmt.Fprintf(os.Stderr, " error_status=%s", meta.Error.Status)
			}
			fmt.Fprintln(os.Stderr)
		}
		if readErr != nil {
			if ctx.Err() != nil {
				return Call{}, ErrProviderUnavailable
			}
			var netErr net.Error
			if errors.Is(readErr, context.DeadlineExceeded) || (errors.As(readErr, &netErr) && netErr.Timeout()) {
				delay = retryDelay(attempt, "")
				continue
			}
			return Call{}, readErr
		}
		if resp.StatusCode == 429 || resp.StatusCode == 500 || resp.StatusCode == 502 || resp.StatusCode == 503 {
			if resp.StatusCode == 429 {
				g.mu.Lock()
				g.RateLimits++
				g.mu.Unlock()
				low := strings.ToLower(string(data))
				if strings.Contains(low, "perday") || strings.Contains(low, "per_day") || strings.Contains(low, "daily") {
					return Call{}, ErrDailyQuota
				}
			}
			delay = retryDelay(attempt, resp.Header.Get("Retry-After"))
			if g.Verbose {
				fmt.Fprintf(os.Stderr, "retry=%d delay=%s\n", attempt+1, delay)
			}
			continue
		}
		if resp.StatusCode < 200 || resp.StatusCode >= 300 {
			return Call{}, fmt.Errorf("Gemini HTTP %d", resp.StatusCode)
		}
		var result struct {
			Candidates []struct {
				Content json.RawMessage `json:"content"`
				Finish  string          `json:"finishReason"`
			} `json:"candidates"`
			Usage struct {
				Total int `json:"totalTokenCount"`
			} `json:"usageMetadata"`
		}
		if err := json.Unmarshal(data, &result); err != nil {
			return Call{}, err
		}
		g.mu.Lock()
		g.Tokens += result.Usage.Total
		g.mu.Unlock()
		if len(result.Candidates) == 0 || result.Candidates[0].Finish == "MALFORMED_FUNCTION_CALL" {
			return Call{}, nil
		}
		raw := result.Candidates[0].Content
		var content struct {
			Parts []struct {
				Text         string `json:"text"`
				Thought      bool   `json:"thought"`
				FunctionCall *Call  `json:"functionCall"`
			} `json:"parts"`
		}
		if err := json.Unmarshal(raw, &content); err != nil {
			return Call{}, err
		}
		var calls []Call
		var answer string
		for _, part := range content.Parts {
			if part.FunctionCall != nil {
				calls = append(calls, *part.FunctionCall)
			}
			if part.Text != "" && !part.Thought {
				answer = part.Text
			}
		}
		if len(calls) > 0 {
			call := calls[0]
			call.Calls = calls
			call.Raw = raw
			call.Attempts = attempt + 1
			return call, nil
		}
		if g.Prompted {
			var parsed struct {
				Tool  string          `json:"tool"`
				Args  json.RawMessage `json:"args"`
				Calls []struct {
					Tool string          `json:"tool"`
					Args json.RawMessage `json:"args"`
				} `json:"calls"`
			}
			if json.Unmarshal([]byte(answer), &parsed) == nil {
				if parsed.Tool != "" && len(parsed.Calls) == 0 {
					return Call{Name: parsed.Tool, Args: parsed.Args, Raw: raw, Attempts: attempt + 1}, nil
				}
				if parsed.Tool == "" && len(parsed.Calls) > 0 && len(parsed.Calls) <= 4 {
					calls := make([]Call, 0, len(parsed.Calls))
					valid := true
					for _, c := range parsed.Calls {
						if c.Tool == "" {
							valid = false
							break
						}
						calls = append(calls, Call{Name: c.Tool, Args: c.Args})
					}
					if valid {
						first := calls[0]
						first.Calls = calls
						first.Raw = raw
						first.Attempts = attempt + 1
						return first, nil
					}
				}
			}
		}
		text, _ := json.Marshal(answer)
		return Call{Args: text, Raw: raw, Attempts: attempt + 1}, nil
	}
	return Call{}, ErrProviderUnavailable
}
