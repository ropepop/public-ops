package main

import (
	"bytes"
	"context"
	"encoding/json"
	"fmt"
	"io"
	"net/http"
	"sort"
	"strings"

	"time"
)

type probeResult struct {
	model, variant string
	ok             int
	durations      []time.Duration
	failures       map[string]int
}

func probe(key string) {
	targets := [][2]string{{"gemma-4-26b-a4b-it", "native-json"}, {"gemini-3.5-flash-lite", "native-no-thinking"}, {"gemini-3.5-flash-lite", "native-json"}}
	fmt.Printf("probe_started=%s\n", time.Now().Format(time.RFC3339))
	gap := make(chan time.Time, 1)
	gap <- time.Now()
	results := make(chan probeResult, len(targets))
	for _, target := range targets {
		model, variant := target[0], target[1]
		func(model, variant string) {
			result := probeResult{model: model, variant: variant, failures: map[string]int{}}
			system := "Call search_places for the place named in the message."
			text := "Inspectors at Central Station."
			params := map[string]any{"type": "object", "properties": map[string]any{"text": map[string]any{"type": "string"}}, "required": []string{"text"}}
			function := map[string]any{"name": "search_places", "description": "Search local place names", "parameters": params}
			native := strings.HasPrefix(variant, "native")
			prompted := strings.HasSuffix(variant, "json")
			if prompted {
				system += ` Reply only with one JSON object {"tool":"search_places","args":{"text":"..."}}.`
			}
			var body map[string]any
			endpoint := "https://generativelanguage.googleapis.com/v1beta/models/" + model + ":generateContent"
			if native {
				body = map[string]any{"systemInstruction": map[string]any{"parts": []any{map[string]string{"text": system}}}, "contents": []any{map[string]any{"role": "user", "parts": []any{map[string]string{"text": text}}}}}
				if !prompted {
					body["tools"] = []any{map[string]any{"functionDeclarations": []any{function}}}
				}
				if variant == "native-minimal" {
					body["generationConfig"] = map[string]any{"thinkingConfig": map[string]string{"thinkingLevel": "minimal"}}
				}
			} else {
				endpoint = "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions"
				body = map[string]any{"model": model, "messages": []any{map[string]string{"role": "system", "content": system}, map[string]string{"role": "user", "content": text}}, "max_tokens": 300, "extra_body": map[string]any{"google": map[string]any{"thinking_config": map[string]string{"thinking_level": "minimal"}}}}
				if !prompted {
					body["tools"] = []any{map[string]any{"type": "function", "function": function}}
				}
			}
			payload, _ := json.Marshal(body)
			for i := 0; i < 10; i++ {
				at := <-gap
				if d := time.Until(at); d > 0 {
					time.Sleep(d)
				}
				gap <- time.Now().Add(2100 * time.Millisecond)
				ctx, cancel := context.WithTimeout(context.Background(), 30*time.Second)
				req, _ := http.NewRequestWithContext(ctx, http.MethodPost, endpoint, bytes.NewReader(payload))
				req.Header.Set("Content-Type", "application/json")
				if native {
					req.Header.Set("x-goog-api-key", key)
				} else {
					req.Header.Set("Authorization", "Bearer "+key)
				}
				started := time.Now()
				resp, err := http.DefaultClient.Do(req)
				elapsed := time.Since(started)
				if err != nil {
					result.failures["request timeout or transport error"]++
					cancel()
					continue
				}
				data, _ := io.ReadAll(io.LimitReader(resp.Body, 1<<20))
				resp.Body.Close()
				cancel()
				if resp.StatusCode < 200 || resp.StatusCode >= 300 {
					var e struct {
						Error struct{ Status, Message string } `json:"error"`
					}
					_ = json.Unmarshal(data, &e)
					msg := strings.ReplaceAll(e.Error.Message, key, "[redacted]")
					result.failures[fmt.Sprintf("http=%d status=%s message=%s", resp.StatusCode, e.Error.Status, msg)]++
					continue
				}
				var decoded map[string]any
				if json.Unmarshal(data, &decoded) != nil {
					result.failures["invalid response JSON"]++
					continue
				}
				encoded, _ := json.Marshal(decoded)
				if !bytes.Contains(encoded, []byte("search_places")) {
					result.failures["missing search_places call"]++
					continue
				}
				result.ok++
				result.durations = append(result.durations, elapsed)
			}
			results <- result
		}(model, variant)
	}
	close(results)
	list := []probeResult{}
	for r := range results {
		list = append(list, r)
	}
	sort.Slice(list, func(i, j int) bool {
		if list[i].model == list[j].model {
			return list[i].variant < list[j].variant
		}
		return list[i].model < list[j].model
	})
	for _, r := range list {
		sort.Slice(r.durations, func(i, j int) bool { return r.durations[i] < r.durations[j] })
		median := time.Duration(0)
		if len(r.durations) > 0 {
			median = r.durations[len(r.durations)/2]
		}
		fmt.Printf("model=%s variant=%s success=%d/10 median_success=%s errors=%v\n", r.model, r.variant, r.ok, median, r.failures)
	}
}
