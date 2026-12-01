package chatanalyzer

import (
	"context"
	"encoding/json"
	"net/http"
	"slices"
	"time"

	"satiksmebot/internal/config"
	"satiksmebot/internal/modelclient"
)

const questionRetryLimit = 1
const secondLookRetryLimit = 3

type ModelError = modelclient.Error
type ModelFailure = modelclient.Failure
type NetworkOptions = modelclient.NetworkOptions
type ModelRun = modelclient.Run
type ModelExecution = modelclient.Execution

type Model struct {
	client      *modelclient.Client
	configError *ModelError
}

func NewModel(cfg config.Config, client *http.Client, options NetworkOptions) *Model {
	if options.MaxAttempts <= 0 {
		options.MaxAttempts = maxBatchSubmissions
	}
	if cfg.SatiksmeChatAnalyzerModelProvider == "" {
		cfg.SatiksmeChatAnalyzerModelProvider = "google"
	}
	var configError *ModelError
	if cfg.SatiksmeChatAnalyzerModelProvider != "google" || cfg.SatiksmeChatAnalyzerModelNativeOllama {
		configError = modelclient.OtherCode("model_provider_unsupported", "analyzer requires Google; native Ollama is unsupported")
	}
	return &Model{client: modelclient.New(cfg, client, options), configError: configError}
}
func (m *Model) Available(ctx context.Context) *ModelError {
	if m.configError != nil {
		return m.configError
	}
	return m.client.Available(ctx, PromptFingerprint())
}

// Provider retries resend identical bytes; only the managed client owns waits and charges.
// A non-empty pin keeps the corrected answer on the model that gave the unreadable one; if that model is
// deferred, the job defers rather than mixing models within one interpretation.
func (m *Model) analyze(ctx context.Context, j *modelclient.Job, items []BatchItem, rows []SearchRow, correction, pin string, second bool, retryAllowed func(context.Context) bool) (CompletionResult, *ModelFailure) {
	const role = "parse"
	retryLimit := questionRetryLimit
	if second {
		retryLimit = secondLookRetryLimit
	}
	fail := func(e *ModelError, id string) (CompletionResult, *ModelFailure) {
		return CompletionResult{}, j.Failure(e, "", id)
	}
	ids, e := j.Models(ctx, role)
	if e != nil {
		return fail(e, "")
	}
	if pin != "" && slices.Contains(ids, pin) {
		ids = []string{pin}
	}
	id, index := ids[0], 0
	retries := 0
	for j.Remaining() > 0 {
		id = ids[index]
		request := buildCompletionRequest(id, items, rows, correction)
		if second {
			request.Messages[0].Content = alightingPrompt()
		}
		body, err := json.Marshal(request)
		if err != nil {
			return fail(modelclient.Other("model request cannot be encoded"), id)
		}
		before := len(j.Trace.Calls)
		raw, e := j.Post(ctx, role, id, body, 1<<20)
		if e == nil {
			result := decodeCompletion(raw, id)
			result.requested = id
			if result.Error != nil {
				j.OutputError(&ModelError{Kind: "output", Message: *result.Error})
			}
			return result, nil
		}
		if ctx.Err() != nil {
			return fail(modelclient.ContextError(ctx), id)
		}
		if e.Kind == "output" {
			message := e.Error()
			return CompletionResult{Selected: id, Error: &message, requested: id}, nil
		}
		retryable := e.Status == 500 || e.Status == 503 || e.Kind == "timeout" || e.Kind == "other" && e.Reason == ""
		if len(j.Trace.Calls) > before && (retryable || e.Code() == "model_http_429" || e.Kind == "status" && e.Status >= 500) {
			// Authoritative waits and fresh siblings keep their turn; optional failure preserves the first plan.
			if retryable && e.RetryAfter <= 3*time.Second && retries < retryLimit && j.Remaining() > 0 && (retryAllowed == nil || retryAllowed(ctx)) {
				retries++
				if waitError := j.Retry(ctx, e); waitError != nil {
					return fail(waitError, id)
				}
				if retryAllowed == nil || retryAllowed(ctx) {
					continue
				}
			}
			return fail(e, id)
		}
		if e.Kind == "deferred" && index+1 < len(ids) && j.Purpose() == "production" {
			index++
			continue
		}
		if e.Kind == "deferred" || e.Kind == "other" && e.Reason != "" || e.Kind == "status" && e.Status < 500 {
			return fail(e, id)
		}
		if index+1 < len(ids) && j.Purpose() == "production" {
			index++
			continue
		}
		if j.Remaining() == 0 {
			return fail(e, id)
		}
		if e := j.Retry(ctx, e); e != nil {
			return fail(e, id)
		}
	}
	return fail(modelclient.OtherCode("model_attempt_budget", "message send allowance exhausted"), id)
}
