package chatanalyzer

import (
	"context"
	"encoding/json"
	"fmt"
	"log"
	"net/http"
	"os"
	"sort"
	"strings"
	"time"

	"satiksmebot/internal/live"
	"satiksmebot/internal/model"
	"satiksmebot/internal/runtime"
	"satiksmebot/internal/store"
)

type Pass struct {
	Collected int64                    `json:"collected"`
	Processed bool                     `json:"processed"`
	RetryAt   time.Time                `json:"retryAt"`
	Batch     *store.ChatAnalyzerBatch `json:"batch"`
}

type Worker struct {
	Settings                   Settings
	Database                   *store.SpacetimeStore
	Collector                  *Collector
	Analyzer                   *Model
	Effects                    *Effects
	Health                     *runtime.State
	Now                        func() time.Time
	CatalogPath                string
	Catalog                    *model.Catalog
	LiveSource                 string
	Client                     *http.Client
	consecutiveModelFailures   int64
	circuitUntil, lastRecovery time.Time
}

func NewWorker(settings Settings, database *store.SpacetimeStore, collector *Collector, analyzer *Model, effects *Effects, catalogPath string, catalog *model.Catalog, liveSource string, client *http.Client) *Worker {
	health := runtime.New(time.Now(), false, "")
	health.ConfigureChatAnalyzer(true, settings.Options.SatiksmeChatAnalyzerDryRun)
	return &Worker{Settings: settings, Database: database, Collector: collector, Analyzer: analyzer, Effects: effects, Health: health, Now: time.Now, CatalogPath: catalogPath, Catalog: catalog, LiveSource: liveSource, Client: client}
}

func ErrorCode(error string) string {
	text := strings.ToLower(strings.TrimSpace(error))
	switch {
	case strings.Contains(text, "not authorized"):
		return "session_unauthorized"
	case strings.Contains(text, "context canceled"):
		return "canceled"
	case strings.Contains(text, "429"):
		return "model_rate_limited"
	case strings.Contains(text, "model endpoint returned 5"):
		return "model_unavailable"
	case strings.Contains(text, "invalid batch decision json"), strings.Contains(text, "decode model response"), strings.Contains(text, "model response had no choices"):
		return "model_output_invalid"
	case strings.Contains(text, "deadline"), strings.Contains(text, "timeout"):
		return "timeout"
	case strings.Contains(text, "circuit"):
		return "model_circuit_open"
	case strings.Contains(text, "model"):
		return "model_request_failed"
	default:
		return "processing_failed"
	}
}

func (w *Worker) maintenance(at time.Time, code string) {
	w.Health.RecordChatAnalyzerMaintenance(at, code)
}
func (w *Worker) recover() {
	now := w.Now()
	if !w.lastRecovery.IsZero() && now.Sub(w.lastRecovery) < 5*time.Minute {
		return
	}
	// The canonical store records terminal batches only. No invented recovery table.
	w.lastRecovery = now
	w.maintenance(now, "")
}

func (w *Worker) Collect(ctx context.Context) (int64, error) {
	at := w.Now()
	result, err := w.Collector.Collect(ctx, w.Database, at)
	if err != nil {
		code := ErrorCode(err.Error())
		session := "error"
		if code == "session_unauthorized" {
			session = "unauthorized"
		}
		w.Health.RecordChatAnalyzerCollection(at, 0, 0, session, code)
		return 0, err
	}
	checkpoints := result.CheckpointMessageIDs
	for _, item := range result.Messages {
		if _, err := w.Database.EnqueueChatAnalyzerMessage(ctx, item); err != nil {
			w.Health.RecordChatAnalyzerCollection(at, 0, 0, "authorized", "storage_failed")
			return 0, err
		}
		if item.MessageID > checkpoints[item.ChatID] {
			checkpoints[item.ChatID] = item.MessageID
		}
	}
	// Stable order keeps multi-chat outcomes deterministic without changing admission.
	chats := make([]string, 0, len(checkpoints))
	for chat := range checkpoints {
		chats = append(chats, chat)
	}
	sort.Strings(chats)
	for _, chat := range chats {
		id := checkpoints[chat]
		if strings.TrimSpace(chat) == "" || id <= 0 {
			continue
		}
		if err := w.Database.SetChatAnalyzerCheckpoint(ctx, chat, id, w.Now()); err != nil {
			w.Health.RecordChatAnalyzerCollection(at, 0, 0, "authorized", "storage_failed")
			return 0, err
		}
	}
	w.Health.RecordChatAnalyzerCollection(at, len(result.Messages), int(result.SkippedStale), "authorized", "")
	return int64(len(result.Messages)), nil
}

func (w *Worker) expire(ctx context.Context, now time.Time) (bool, error) {
	age := w.Settings.Options.SatiksmeChatAnalyzerMaxMessageAge
	if age <= 0 {
		return true, nil
	}
	pending, err := w.Database.ListPendingChatAnalyzerMessages(ctx, 5000)
	if err != nil {
		return false, err
	}
	expired := 0
	for _, item := range pending {
		if item.MessageDate.IsZero() || !item.MessageDate.Before(now.Add(-age)) {
			continue
		}
		err := w.Database.MarkChatAnalyzerMessageProcessed(ctx, store.ChatAnalyzerMessageOutcome{ID: item.ID, Status: "ignored", AnalysisJSON: batchOutcomeJSON("", "ignored", "message exceeded processing age limit", nil), ProcessedAt: now})
		if err != nil {
			return false, err
		}
		expired++
	}
	w.Health.RecordChatAnalyzerExpiredPending(expired)
	return len(pending) < 5000, nil
}

func (w *Worker) reconcile(ctx context.Context, pending []store.ChatAnalyzerMessage, now time.Time) ([]store.ChatAnalyzerMessage, int64, error) {
	seen := make(map[string]struct{})
	var ids []string
	var since time.Time
	for _, item := range pending {
		action := strings.TrimSpace(item.AppliedActionID)
		if !strings.HasPrefix(action, chatAnalyzerActionIDPrefix) {
			continue
		}
		if _, ok := seen[action]; !ok {
			seen[action] = struct{}{}
			ids = append(ids, action)
		}
		for _, at := range []time.Time{item.MessageDate, item.ReceivedAt, item.ProcessedAt} {
			if !at.IsZero() && (since.IsZero() || at.Before(since)) {
				since = at.UTC()
			}
		}
	}
	if len(ids) == 0 {
		return pending, 0, nil
	}
	if since.After(now) {
		since = time.Unix(0, 0).UTC()
	}
	committed, err := w.Effects.Reports.CommittedActionIDs(ctx, ids, since)
	if err != nil {
		return nil, 0, err
	}
	remaining := make([]store.ChatAnalyzerMessage, 0, len(pending))
	var count int64
	id := chatAnalyzerBatchID(now) + "-reconcile"
	for _, item := range pending {
		if _, ok := committed[strings.TrimSpace(item.AppliedActionID)]; !ok {
			remaining = append(remaining, item)
			continue
		}
		analysis := strings.TrimSpace(item.AnalysisJSON)
		if analysis == "" {
			analysis = batchOutcomeJSON(item.BatchID, "reconciled", "action was committed before message finalization", nil)
		}
		err := w.Database.MarkChatAnalyzerMessageProcessed(ctx, store.ChatAnalyzerMessageOutcome{ID: item.ID, Status: "applied", AnalysisJSON: analysis, AppliedActionID: strings.TrimSpace(item.AppliedActionID), AppliedTargetKey: item.AppliedTargetKey, BatchID: id, ProcessedAt: now})
		if err != nil {
			return nil, 0, err
		}
		count++
	}
	if count > 0 {
		err := w.Database.SaveChatAnalyzerBatch(ctx, store.ChatAnalyzerBatch{ID: id, Status: "completed", StartedAt: now, FinishedAt: now, MessageCount: count, AppliedCount: count, Model: strings.TrimSpace(w.Settings.Options.SatiksmeChatAnalyzerModelName), ResultJSON: batchOutcomeJSON(id, "reconciled", "actions committed before message finalization", nil)})
		if err != nil {
			return nil, 0, err
		}
	}
	return remaining, count, nil
}

func (w *Worker) live(ctx context.Context, catalog *model.Catalog) []model.LiveVehicle {
	ctx, cancel := context.WithTimeout(ctx, 8*time.Second)
	defer cancel()
	vehicles, err := live.FetchVehicles(ctx, w.Client, w.LiveSource, catalog, w.Now())
	if err != nil {
		return nil
	}
	return vehicles
}

func (w *Worker) ProcessPending(ctx context.Context) (Pass, error) {
	now := w.Now()
	complete, err := w.expire(ctx, now)
	if err != nil {
		w.maintenance(now, "pending_expiry_failed")
		return Pass{}, err
	}
	if !complete {
		w.maintenance(now, "")
		return Pass{}, nil
	}
	limit := int64(w.Settings.Options.SatiksmeChatAnalyzerBatchLimit)
	if limit < 5000 {
		limit = 5000
	}
	pending, err := w.Database.ListPendingChatAnalyzerMessages(ctx, limit)
	if err != nil {
		w.maintenance(now, "pending_list_failed")
		return Pass{}, err
	}
	pending, reconciled, err := w.reconcile(ctx, pending, now)
	if err != nil {
		w.maintenance(now, "action_reconciliation_failed")
		return Pass{}, err
	}
	pass := Pass{Processed: reconciled > 0}
	if len(pending) == 0 {
		w.maintenance(now, "")
		return pass, nil
	}
	if w.circuitUntil.After(now) {
		pass.RetryAt = w.circuitUntil
		w.maintenance(now, "")
		return pass, nil
	}
	ready := make([]store.ChatAnalyzerMessage, 0, w.Settings.Options.SatiksmeChatAnalyzerBatchLimit)
	for _, item := range pending {
		if w.Settings.Ready(item, now) {
			if len(ready) < w.Settings.Options.SatiksmeChatAnalyzerBatchLimit {
				ready = append(ready, item)
			}
		} else {
			retry := item.ProcessedAt.Add(w.Settings.RetryDelay(messageProcessingAttempts(item)))
			if pass.RetryAt.IsZero() || retry.Before(pass.RetryAt) {
				pass.RetryAt = retry
			}
		}
	}
	if len(ready) == 0 {
		w.maintenance(now, "")
		return pass, nil
	}
	if body, err := os.ReadFile(w.CatalogPath); err == nil {
		var catalog model.Catalog
		if json.Unmarshal(body, &catalog) == nil {
			w.Catalog = &catalog
		}
	}
	catalog := w.Catalog
	vehicles := w.live(ctx, catalog)
	incidents, err := w.Effects.Reports.ListActiveIncidents(ctx, catalog, now, 0, 50)
	if err != nil {
		w.maintenance(now, "incident_load_failed")
		return Pass{}, err
	}
	w.maintenance(now, "")
	batch, err := w.ProcessBatch(ctx, catalog, vehicles, incidents, ready, now)
	if err != nil {
		return Pass{}, err
	}
	code := ""
	if batch.Status == "failed" {
		code = ErrorCode(batch.Error)
	}
	w.Health.RecordChatAnalyzerProcess(batch.FinishedAt, batch.ID, batch.Status, batch.SelectedModel, code, w.circuitUntil)
	return Pass{Processed: true, Batch: &batch}, nil
}

func (w *Worker) finalize(ctx context.Context, batch store.ChatAnalyzerBatch, outcomes []store.ChatAnalyzerMessageOutcome) error {
	for _, outcome := range outcomes {
		if err := w.Database.MarkChatAnalyzerMessageProcessed(ctx, outcome); err != nil {
			return err
		}
	}
	return w.Database.SaveChatAnalyzerBatch(ctx, batch)
}

func (w *Worker) ProcessBatch(ctx context.Context, catalog *model.Catalog, vehicles []model.LiveVehicle, incidents []model.IncidentSummary, messages []store.ChatAnalyzerMessage, now time.Time) (store.ChatAnalyzerBatch, error) {
	if w.circuitUntil.After(now) {
		return store.ChatAnalyzerBatch{}, fmt.Errorf("model circuit is open until %s", w.circuitUntil.UTC().Format(time.RFC3339))
	}
	if len(messages) == 0 {
		return store.ChatAnalyzerBatch{}, nil
	}
	batch := store.ChatAnalyzerBatch{ID: chatAnalyzerBatchID(now), Status: "running", DryRun: w.Settings.Options.SatiksmeChatAnalyzerDryRun, StartedAt: now, MessageCount: int64(len(messages)), Model: strings.TrimSpace(w.Settings.Options.SatiksmeChatAnalyzerModelName)}
	err := w.processBatch(ctx, catalog, vehicles, incidents, messages, &batch, now)
	if err != nil {
		batch.Status = "failed"
		batch.FinishedAt = w.Now()
		if batch.Error == "" {
			batch.Error = "interrupted before completion"
		}
		if batch.ErrorCount == 0 {
			batch.ErrorCount = int64(len(messages))
		}
		// A terminal failure receipt is independent of the canceled operation.
		finish, cancel := context.WithTimeout(context.Background(), 15*time.Second)
		_ = w.Database.SaveChatAnalyzerBatch(finish, batch)
		cancel()
		w.Health.RecordChatAnalyzerProcess(w.Now(), batch.ID, batch.Status, batch.SelectedModel, ErrorCode(err.Error()), w.circuitUntil)
	}
	return batch, err
}

func (w *Worker) processBatch(ctx context.Context, catalog *model.Catalog, vehicles []model.LiveVehicle, incidents []model.IncidentSummary, messages []store.ChatAnalyzerMessage, batch *store.ChatAnalyzerBatch, now time.Time) error {
	directory := BuildStopDirectory(catalog)
	items := make([]BatchItem, 0, len(messages))
	for _, message := range messages {
		items = append(items, BatchItem{Message: message, Candidates: BuildCandidateContext(catalog, vehicles, incidents, message.Text), StopDirectory: directory})
	}
	completion, failure := w.Analyzer.Analyze(ctx, items, incidents, nil, nil)
	if failure != nil {
		w.consecutiveModelFailures++
		if w.consecutiveModelFailures >= 3 {
			w.circuitUntil = now.Add(10 * time.Minute)
		}
		batch.Status = "failed"
		batch.FinishedAt = w.Now()
		batch.SelectedModel = strings.TrimSpace(failure.Selected)
		batch.Error = failure.Error.Error()
		batch.ErrorCount = int64(len(messages))
		outcomes := make([]store.ChatAnalyzerMessageOutcome, 0, len(messages))
		for _, message := range messages {
			outcomes = append(outcomes, store.ChatAnalyzerMessageOutcome{ID: message.ID, Status: "pending", AnalysisJSON: analysisJSONWithProcessingAttempt(batchOutcomeJSON(batch.ID, "model_error", batch.Error, nil), int(nextMessageProcessingAttempt(message))), AppliedActionID: message.AppliedActionID, AppliedTargetKey: message.AppliedTargetKey, BatchID: batch.ID, LastError: batch.Error, ProcessedAt: batch.FinishedAt})
		}
		return w.finalize(ctx, *batch, outcomes)
	}
	w.consecutiveModelFailures = 0
	w.circuitUntil = time.Time{}
	decision := completion.Decision
	batch.SelectedModel = strings.TrimSpace(completion.Selected)
	if batch.SelectedModel == "" {
		batch.SelectedModel = strings.TrimSpace(decision.ModelMeta.SelectedModel)
	}
	batch.ResultJSON = completion.Content
	if validateUniqueBatchDecisionSources(items, decision) == nil {
		fresh := w.live(ctx, catalog)
		reasoning := append([]BatchItem(nil), items...)
		if len(fresh) > 0 {
			for i := range reasoning {
				reasoning[i].Candidates = BuildCandidateContext(catalog, fresh, incidents, reasoning[i].Message.Text)
			}
		}
		reasoning, ids := locationReasoningItems(reasoning, decision)
		if len(ids) > 0 {
			if reasoned, failed := w.Analyzer.Analyze(ctx, reasoning, incidents, &decision, ids); failed == nil {
				decision = mergeLocationReasoningDecision(decision, reasoned.Decision, ids)
				items = reasoning
				if strings.TrimSpace(reasoned.Selected) != "" {
					batch.SelectedModel = strings.TrimSpace(reasoned.Selected)
				}
				batch.ResultJSON = combinedBatchResultJSON(completion.Content, reasoned.Content)
			}
		}
	}
	batch.ReportCount = int64(len(decision.Reports))
	batch.VoteCount = int64(len(decision.Votes))
	batch.IgnoredCount = int64(len(decision.Ignored))
	var outcomes map[int64]batchMessageOutcome
	if err := validateUniqueBatchDecisionSources(items, decision); err != nil {
		batch.ErrorCount = int64(len(items))
		outcomes = make(map[int64]batchMessageOutcome, len(items))
		for _, item := range items {
			outcomes[item.Message.MessageID] = batchMessageOutcome{status: "uncertain", analysisJSON: batchOutcomeJSON(batch.ID, "invalid_model_output", err.Error(), nil), lastError: err.Error()}
		}
	} else {
		var stats EffectStats
		var err error
		outcomes, stats, err = w.Effects.Evaluate(ctx, catalog, incidents, items, decision, batch.ID, now)
		if err != nil {
			return err
		}
		batch.IgnoredCount += stats.Expired
		batch.WouldApply = stats.WouldApply
		batch.AppliedCount = stats.Applied
		batch.ErrorCount = stats.Errors
	}
	batch.Status = "completed"
	batch.FinishedAt = w.Now()
	final := make([]store.ChatAnalyzerMessageOutcome, 0, len(messages))
	for _, message := range messages {
		outcome, ok := outcomes[message.MessageID]
		if !ok {
			outcome = batchMessageOutcome{status: "ignored", analysisJSON: batchOutcomeJSON(batch.ID, "ignored", "model returned no decision", nil), lastError: "model returned no decision"}
		}
		final = append(final, store.ChatAnalyzerMessageOutcome{ID: message.ID, Status: outcome.status, AnalysisJSON: analysisJSONWithProcessingAttempt(outcome.analysisJSON, int(nextMessageProcessingAttempt(message))), AppliedActionID: outcome.appliedActionID, AppliedTargetKey: outcome.appliedTargetKey, BatchID: batch.ID, LastError: outcome.lastError, ProcessedAt: batch.FinishedAt})
	}
	return w.finalize(ctx, *batch, final)
}

func (w *Worker) Once(ctx context.Context) (Pass, error) {
	w.recover()
	collected, err := w.Collect(ctx)
	if err != nil {
		return Pass{}, err
	}
	pass, err := w.ProcessPending(ctx)
	pass.Collected = collected
	return pass, err
}

func (w *Worker) Run(ctx context.Context) error {
	defer w.Collector.Shutdown()
	w.recover()
	var nextCollect, last time.Time
	nextProcess := w.Settings.Scheduled(w.Now())
	var delay time.Duration
	for {
		if err := ctx.Err(); err != nil {
			return nil
		}
		timer := time.NewTimer(delay)
		select {
		case <-ctx.Done():
			timer.Stop()
			return nil
		case <-timer.C:
		}
		now := w.Now()
		w.recover()
		if !now.Before(nextCollect) {
			count, err := w.Collect(ctx)
			if err != nil {
				log.Print("private analyzer collection failed")
			} else if count > 0 {
				event := w.Settings.Throttled(now, last)
				if nextProcess.IsZero() || event.Before(nextProcess) {
					nextProcess = event
				}
			}
			nextCollect = now.Add(w.Settings.Options.SatiksmeChatAnalyzerPollInterval)
		}
		var retry time.Time
		if !now.Before(nextProcess) {
			pass, err := w.ProcessPending(ctx)
			if err != nil {
				log.Print("private analyzer processing failed")
				pass = Pass{}
			}
			if pass.Processed {
				last = now
			}
			nextProcess = w.Settings.Throttled(w.Settings.Scheduled(now.Add(time.Second)), last)
			if !pass.RetryAt.IsZero() {
				retry = w.Settings.Throttled(pass.RetryAt, last)
				if nextProcess.IsZero() || retry.Before(nextProcess) {
					nextProcess = retry
				}
			}
		}
		delay = w.Settings.Delay(now, nextCollect, nextProcess, retry)
	}
}
