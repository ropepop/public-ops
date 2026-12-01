package chatanalyzer

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"encoding/json"
	"fmt"
	"sort"
	"time"

	"satiksmebot/internal/model"
	"satiksmebot/internal/modelclient"
	"satiksmebot/internal/store"
)

// maxBatchSubmissions covers the first answer, its correction, the optional clear second look and retries.
const maxBatchSubmissions = 6

type BatchInput struct {
	Catalog      *model.Catalog
	Vehicles     []model.LiveVehicle
	Incidents    []model.IncidentSummary
	Messages     []store.ChatAnalyzerMessage
	Context      []store.ChatAnalyzerMessage
	Execution    ModelRun `json:"execution,omitempty"`
	retryAllowed func(context.Context) bool
}

type Plan struct {
	Decision   BatchDecision                  `json:"decision"`
	Actions    []store.ChatAnalyzerAction     `json:"actions"`
	Sources    []store.ChatAnalyzerSourcePlan `json:"sources"`
	Selected   string                         `json:"selected"`
	ResultJSON string                         `json:"resultJson"`
	Execution  ModelExecution                 `json:"execution"`
	Reused     *SavedAnswer                   `json:"reused,omitempty"`
}

// AnalyzeBatch interprets exactly one primary without storage writes or public effects.
func (m *Model) AnalyzeBatch(ctx context.Context, input BatchInput) (Plan, *ModelFailure) {
	return m.analyzeBatch(ctx, input, nil)
}

func (m *Model) analyzeBatch(ctx context.Context, input BatchInput, saved map[string]SavedAnswer) (Plan, *ModelFailure) {
	if m.configError != nil {
		return Plan{}, &ModelFailure{Status: "failed", Error: m.configError}
	}
	input.Execution.PromptSHA256 = PromptFingerprint()
	if input.Execution.SubmissionLimit <= 0 || input.Execution.SubmissionLimit > maxBatchSubmissions {
		input.Execution.SubmissionLimit = maxBatchSubmissions
	}
	ctx, cancel, job := m.client.NewJob(ctx, input.Execution)
	defer cancel()
	var plan Plan
	fail := func(message string) (Plan, *ModelFailure) {
		failure := job.Failure(modelclient.OtherCode("model_output_invalid", message), "", plan.Selected)
		plan.Execution = failure.Execution
		return plan, failure
	}
	if ctx.Err() != nil {
		return plan, job.Failure(modelclient.ContextError(ctx), "", "")
	}
	if len(input.Messages) != 1 {
		return fail("analysis requires exactly one primary message")
	}
	rows := SearchLocations(input, hostQueries(input))
	if skipped, ok := skipUnpostable(input, rows); ok {
		return skipped, nil
	}
	items := buildBatchItems(input)
	trace := AnswerTrace{Rows: rows, Answers: []string{}}
	// Cache hits precede reservation; misses share this job's original deadline and send allowance.
	question := func(correction, pin string, second bool) (CompletionResult, *SavedAnswer, *ModelFailure) {
		modelID := input.Execution.ParserModel
		if pin != "" {
			modelID = pin
		}
		request := buildCompletionRequest(modelID, items, rows, correction)
		if second {
			request.Messages[0].Content = alightingPrompt()
		}
		body, _ := json.Marshal(request)
		if cached, ok := saved[string(body)]; ok {
			answer, err := decodeAnswer(cached.Answer)
			if err == nil {
				return CompletionResult{Answer: answer, Content: cached.Answer, Selected: cached.Selected, requested: modelID}, &cached, nil
			}
		}
		result, failure := m.analyze(ctx, job, items, rows, correction, pin, second, input.retryAllowed)
		return result, nil, failure
	}
	correction, pin := "", ""
	for len(trace.Answers) < 2 {
		completion, reused, failure := question(correction, pin, false)
		if failure != nil {
			plan.Execution = failure.Execution
			plan.ResultJSON = mustJSON(trace)
			return plan, failure
		}
		plan.Selected, plan.Reused = completion.Selected, reused
		trace.Answers = append(trace.Answers, completion.Content)
		if completion.Error != nil {
			correction, pin = *completion.Error, completion.requested
			continue
		}
		accepted, err := finishAnswer(input, completion.Answer, rows)
		if err != nil {
			return fail(err.Error())
		}
		if completion.Answer.Kind == "clear" {
			second := &SecondLookTrace{}
			trace.SecondLook = second
			before := len(job.Trace.Calls)
			again, cached, problem := question("", completion.requested, true)
			second.Reused = cached
			second.Sends = len(job.Trace.Calls) - before
			if problem != nil {
				second.Error = problem.Error.Code()
			} else {
				request := buildCompletionRequest(again.requested, items, rows, "")
				request.Messages[0].Content = alightingPrompt()
				second.Request, _ = json.Marshal(request)
				second.Answer, second.Selected = again.Content, again.Selected
				if again.Error != nil {
					second.Error = "model_output_invalid"
				} else if again.Answer.Kind == "present" {
					candidate, e := finishAnswer(input, again.Answer, rows)
					if e == nil && len(candidate.Actions) > 0 {
						accepted = candidate
						plan.Selected = again.Selected
						second.Used = true
					}
				}
			}
		}
		plan.Decision, plan.Actions, plan.Sources = accepted.Decision, accepted.Actions, accepted.Sources
		plan.ResultJSON = mustJSON(trace)
		// An optional failure never defers the successfully answered primary; charges/cooldowns remain.
		job.Trace.Status, job.Trace.Code, job.Trace.RetryAt = "completed", "", time.Time{}
		if len(job.Trace.Calls) == 0 && plan.Reused != nil {
			job.Trace.Status = "reused"
		}
		plan.Execution = job.Complete()
		return plan, nil
	}
	plan.ResultJSON = mustJSON(trace)
	return fail(correction)
}

// Every possible action, including votes and vehicles, must come from an unblocked offered row.
func skipUnpostable(input BatchInput, rows []SearchRow) (Plan, bool) {
	if len(input.Messages) != 1 {
		return Plan{}, false
	}
	for _, row := range rows {
		if row.Blocked == "" {
			return Plan{}, false
		}
	}
	decision := BatchDecision{HostOutcome: "no_postable_rows", Reports: []BatchReportDecision{}, Votes: []BatchVoteDecision{}, Ignored: []BatchIgnoredDecision{}}
	message := input.Messages[0]
	now := time.Now().UTC()
	return Plan{Decision: decision, Actions: []store.ChatAnalyzerAction{},
		Sources:    []store.ChatAnalyzerSourcePlan{{ID: message.ID, Attempt: message.Attempts, AnalysisJSON: mustJSON(decision)}},
		ResultJSON: mustJSON(AnswerTrace{Rows: rows, Answers: []string{}}),
		Execution:  ModelExecution{Status: "skipped", Code: "no_postable_rows", StartedAt: now, FinishedAt: now}}, true
}

// hostQueries is the only text host search reads: PRIMARY and each of its reply ancestors.
func hostQueries(input BatchInput) []string {
	if len(input.Messages) != 1 {
		return nil
	}
	primary, earlier := input.Messages[0], messageContext(input)
	byID := make(map[int64]BatchItem, len(earlier))
	for _, message := range earlier {
		byID[message.MessageID] = BatchItem{Message: message}
	}
	queries := []string{primary.Text}
	for _, message := range earlier {
		if replyAncestor(primary, message.MessageID, byID) {
			queries = append(queries, message.Text)
		}
	}
	return queries
}

func buildBatchItems(input BatchInput) []BatchItem {
	items := make([]BatchItem, 0, len(input.Messages)+len(input.Context))
	seen := make(map[string]bool)
	for _, message := range input.Messages {
		seen[message.ID] = true
		items = append(items, BatchItem{Message: message})
	}
	for _, message := range messageContext(input) {
		if seen[message.ID] {
			continue
		}
		seen[message.ID] = true
		items = append(items, BatchItem{Message: message, ContextOnly: true})
	}
	sort.Slice(items, func(i, j int) bool {
		if !items[i].Message.MessageDate.Equal(items[j].Message.MessageDate) {
			return items[i].Message.MessageDate.Before(items[j].Message.MessageDate)
		}
		return items[i].Message.MessageID < items[j].Message.MessageID
	})
	speakers := make(map[int64]string)
	for i := range items {
		sender := items[i].Message.SenderID
		if speakers[sender] == "" {
			speakers[sender] = fmt.Sprintf("p%d", len(speakers)+1)
		}
		items[i].Speaker = speakers[sender]
	}
	return items
}

// The database and replay callers share the same bounded evidence projection.
func messageContext(input BatchInput) []store.ChatAnalyzerMessage {
	if len(input.Messages) != 1 {
		return nil
	}
	primary := input.Messages[0]
	var recent []store.ChatAnalyzerMessage
	byID := make(map[int64]BatchItem)
	for _, message := range input.Context {
		if message.ID == primary.ID || message.ChatID != primary.ChatID || message.MessageDate.IsZero() || message.MessageDate.After(primary.MessageDate) {
			continue
		}
		byID[message.MessageID] = BatchItem{Message: message}
		if !message.MessageDate.Before(primary.MessageDate.Add(-30 * time.Minute)) {
			recent = append(recent, message)
		}
	}
	sort.Slice(recent, func(i, j int) bool {
		if recent[i].MessageDate.Equal(recent[j].MessageDate) {
			return recent[i].MessageID > recent[j].MessageID
		}
		return recent[i].MessageDate.After(recent[j].MessageDate)
	})
	if len(recent) > 20 {
		recent = recent[:20]
	}
	seen := make(map[string]bool)
	out := make([]store.ChatAnalyzerMessage, 0, len(recent)+3)
	for _, message := range recent {
		if !seen[message.ID] {
			seen[message.ID] = true
			out = append(out, message)
		}
	}
	for _, item := range byID {
		if !seen[item.Message.ID] && replyAncestor(primary, item.Message.MessageID, byID) {
			seen[item.Message.ID] = true
			out = append(out, item.Message)
		}
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].MessageDate.Equal(out[j].MessageDate) {
			return out[i].MessageID < out[j].MessageID
		}
		return out[i].MessageDate.Before(out[j].MessageDate)
	})
	return out
}

func chatAnalyzerActionID(primary string, ordinal int) string {
	sum := sha256.Sum256([]byte(fmt.Sprintf("satiksme-chat-action-v2\x00%s\x00%d", primary, ordinal)))
	return "chat-action-" + hex.EncodeToString(sum[:12])
}

// PromptFingerprint binds semantic resolution and send bounds, not retry timing.
// Exact serialized request bytes remain the independent answer-cache key.
func PromptFingerprint() string {
	var requests []completionRequest
	for _, id := range append([]string{""}, googleMinimalThinkingModels[:]...) {
		requests = append(requests, buildCompletionRequest(id, nil, nil, ""))
	}
	body, err := json.Marshal(map[string]any{"requests": requests, "secondPrompt": alightingPrompt(), "resolutionPolicy": "one-primary-skip-unpostable-clear-second-look-one-correction-six-sends-v3"})
	if err != nil {
		panic(err)
	}
	sum := sha256.Sum256(body)
	return hex.EncodeToString(sum[:])
}
