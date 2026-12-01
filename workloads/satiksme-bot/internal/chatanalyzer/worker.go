package chatanalyzer

import (
	"context"
	"encoding/json"
	"errors"
	"fmt"
	"log"
	"net/http"
	"os"
	"slices"
	"sort"
	"strings"
	"time"

	"satiksmebot/internal/live"
	"satiksmebot/internal/model"
	"satiksmebot/internal/runtime"
	"satiksmebot/internal/store"
)

// maxOutputAttempts bounds failed unreadable jobs independently of provider failures.
const maxOutputAttempts = 3

type Pass struct {
	Collected int64                    `json:"collected"`
	Processed bool                     `json:"processed"`
	RetryAt   time.Time                `json:"retryAt"`
	Batch     *store.ChatAnalyzerBatch `json:"batch"`
}

type Worker struct {
	Settings        Settings
	Database        *store.SpacetimeStore
	Collector       *Collector
	Analyzer        *Model
	Effects         *Effects
	Health          *runtime.State
	Now             func() time.Time
	CatalogPath     string
	Catalog         *model.Catalog
	LiveSource      string
	Client          *http.Client
	retryTurn       bool
	oldestFreshTurn bool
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
	case strings.Contains(text, "model"):
		return "model_request_failed"
	default:
		return "processing_failed"
	}
}

func (w *Worker) maintenance(at time.Time, code string) {
	w.Health.RecordChatAnalyzerMaintenance(at, code)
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

func (w *Worker) expire(ctx context.Context, pending []store.ChatAnalyzerMessage, now time.Time) ([]store.ChatAnalyzerMessage, error) {
	age := w.Settings.Options.SatiksmeChatAnalyzerMaxMessageAge
	fresh := make([]store.ChatAnalyzerMessage, 0, len(pending))
	expired := 0
	for _, item := range pending {
		if age <= 0 || item.MessageDate.IsZero() || !item.MessageDate.Before(now.Add(-age)) {
			fresh = append(fresh, item)
			continue
		}
		if err := w.Database.MarkChatAnalyzerMessageProcessed(ctx, store.ChatAnalyzerMessageOutcome{ID: item.ID, Status: "ignored", LastError: "source_expired", ProcessedAt: now}); err != nil {
			return nil, err
		}
		expired++
	}
	w.Health.RecordChatAnalyzerExpiredPending(expired)
	return fresh, nil
}

func (w *Worker) live(ctx context.Context, catalog *model.Catalog) []model.LiveVehicle {
	ctx, cancel := context.WithTimeout(ctx, 8*time.Second)
	defer cancel()
	vehicles, err := live.FetchVehicles(ctx, w.Client, w.LiveSource, catalog, w.Now())
	if err != nil {
		return nil
	}
	if vehicles == nil {
		return []model.LiveVehicle{}
	}
	return vehicles
}

func (w *Worker) reloadCatalog() {
	if body, err := os.ReadFile(w.CatalogPath); err == nil {
		var next model.Catalog
		if json.Unmarshal(body, &next) == nil {
			w.Catalog = &next
		}
	}
}

func (w *Worker) ProcessPending(ctx context.Context) (Pass, error) {
	now := w.Now()
	actions, err := w.Database.PrepareChatAnalyzerWork(ctx, 5000)
	if err != nil {
		return Pass{}, err
	}
	var current []model.LiveVehicle
	liveLoaded := false
	for _, action := range actions {
		if action.Request != nil && action.Request.TargetType == TargetVehicle {
			w.reloadCatalog()
			current = w.live(ctx, w.Catalog)
			liveLoaded = current != nil
			break
		}
	}
	stats, err := w.Effects.ApplyReady(ctx, actions, current)
	if err != nil {
		return Pass{}, err
	}
	pass := Pass{Processed: stats.Applied > 0 || stats.Errors > 0 || stats.Expired > 0}
	pending, nextRetry, err := w.Database.ListPendingChatAnalyzerMessages(ctx, 5000)
	pass.RetryAt = nextRetry
	if err != nil {
		return pass, err
	}
	pending, err = w.expire(ctx, pending, now)
	if err != nil {
		return pass, err
	}
	if len(pending) == 0 {
		w.maintenance(now, "")
		return pass, nil
	}
	fresh, oldest, retry := -1, -1, -1
	for i, message := range pending {
		if message.Attempts == 0 {
			if fresh < 0 || message.MessageDate.After(pending[fresh].MessageDate) {
				fresh = i
			}
			if oldest < 0 || message.MessageDate.Before(pending[oldest].MessageDate) {
				oldest = i
			}
		} else if retry < 0 || message.ProcessedAt.Before(pending[retry].ProcessedAt) {
			retry = i
		}
	}
	if w.oldestFreshTurn {
		fresh = oldest
	}
	selected := fresh
	if selected < 0 || w.retryTurn && retry >= 0 {
		selected = retry
	}
	ready := pending[selected : selected+1]
	if !liveLoaded {
		w.reloadCatalog()
	}
	catalog := w.Catalog
	vehicles := current
	if !liveLoaded {
		vehicles = w.live(ctx, catalog)
	}
	incidents, err := w.Effects.Reports.ListActiveIncidents(ctx, catalog, now, 0, 50)
	if err != nil {
		w.maintenance(now, "incident_load_failed")
		return Pass{}, err
	}
	w.maintenance(now, "")
	var batch store.ChatAnalyzerBatch
	order := []int{selected}
	for i := range pending {
		if i != selected {
			order = append(order, i)
		}
	}
	for _, index := range order {
		ready = pending[index : index+1]
		batch, err = w.ProcessBatch(ctx, catalog, vehicles, incidents, ready, now)
		if err == nil {
			break
		}
		var deferred *ModelError
		if !errors.As(err, &deferred) || batch.MessageCount > 0 {
			return pass, err
		}
		if deferred.Kind == "deferred" && (pass.RetryAt.IsZero() || deferred.RetryAt.Before(pass.RetryAt)) {
			pass.RetryAt = deferred.RetryAt
		}
		w.maintenance(now, deferred.Code())
		// An unavailable model must not strand a later model-free decision.
	}
	if err != nil {
		var unavailable *ModelError
		if errors.As(err, &unavailable) && unavailable.Kind == "deferred" {
			return pass, nil
		}
		return pass, err
	}
	if batch.MessageCount > 0 {
		w.retryTurn = ready[0].Attempts == 0
		if w.retryTurn {
			w.oldestFreshTurn = !w.oldestFreshTurn
		}
	}
	code := ""
	if batch.Status == "failed" {
		code = batch.Error
	}
	w.Health.RecordChatAnalyzerProcess(batch.FinishedAt, batch.ID, batch.Status, batch.SelectedModel, code)
	return Pass{Processed: true, Batch: &batch}, nil
}

func (w *Worker) ProcessBatch(ctx context.Context, catalog *model.Catalog, vehicles []model.LiveVehicle, incidents []model.IncidentSummary, messages []store.ChatAnalyzerMessage, now time.Time) (store.ChatAnalyzerBatch, error) {

	if len(messages) == 0 {
		return store.ChatAnalyzerBatch{}, nil
	}
	if len(messages) != 1 {
		return store.ChatAnalyzerBatch{}, fmt.Errorf("one primary per dialogue is required")
	}
	ids := []string{messages[0].ID}
	contextMessages, err := w.Database.ChatAnalyzerContext(ctx, ids)
	if err != nil {
		return store.ChatAnalyzerBatch{}, err
	}
	input := BatchInput{Catalog: catalog, Vehicles: vehicles, Incidents: incidents, Messages: messages, Context: contextMessages}
	if _, skip := skipUnpostable(input, SearchLocations(input, hostQueries(input))); !skip {
		if failure := w.Analyzer.Available(ctx); failure != nil {
			return store.ChatAnalyzerBatch{}, failure
		}
	}
	// Re-read durable source state before a model call, including after a lost acknowledgement.
	sources, err := w.Database.BeginChatAnalyzerAnalysis(ctx, ids)
	if err != nil || len(sources) == 0 {
		return store.ChatAnalyzerBatch{}, err
	}
	batch := store.ChatAnalyzerBatch{ID: chatAnalyzerBatchID(now), Status: "failed", DryRun: w.Settings.Options.SatiksmeChatAnalyzerDryRun, StartedAt: now, MessageCount: int64(len(sources)), Model: strings.TrimSpace(w.Settings.Options.SatiksmeChatAnalyzerModelName)}
	var plan Plan
	analysisCtx := ctx
	contextMessages = messageContext(BatchInput{Messages: sources, Context: contextMessages})
	retryAllowed := func(ctx context.Context) bool {
		pending, _, err := w.Database.ListPendingChatAnalyzerMessages(ctx, 5000)
		if err != nil {
			return false
		}
		return !slices.ContainsFunc(pending, func(m store.ChatAnalyzerMessage) bool { return m.ID != sources[0].ID && m.Attempts == 0 })
	}
	for {
		if err != nil {
			return batch, w.failAnalysis(ctx, &batch, sources, err, ModelExecution{})
		}
		var failure *ModelFailure
		plan, failure = w.Analyzer.AnalyzeBatch(analysisCtx, BatchInput{Catalog: catalog, Vehicles: vehicles, Incidents: incidents,
			Messages: sources, Context: contextMessages, retryAllowed: retryAllowed})
		if failure == nil {
			break
		}
		if failure.Error.Code() == "model_input_capacity" && len(failure.Execution.Calls) == 0 && failure.Execution.PriorReservations == 0 && !failure.Execution.Deadline.IsZero() {
			// Only unsubmitted parser packing can shrink without repeating a charged interpretation.
			if deadline, bounded := analysisCtx.Deadline(); !bounded || failure.Execution.Deadline.Before(deadline) {
				bounded, cancel := context.WithDeadline(analysisCtx, failure.Execution.Deadline)
				defer cancel()
				analysisCtx = bounded
			}

			byID := map[int64]BatchItem{sources[0].MessageID: {Message: sources[0]}}
			for _, message := range contextMessages {
				byID[message.MessageID] = BatchItem{Message: message}
			}
			oldest := -1
			for i, message := range contextMessages {
				if replyAncestor(sources[0], message.MessageID, byID) {
					continue
				}
				if oldest < 0 || message.MessageDate.Before(contextMessages[oldest].MessageDate) || message.MessageDate.Equal(contextMessages[oldest].MessageDate) && message.MessageID < contextMessages[oldest].MessageID {
					oldest = i
				}
			}
			if oldest >= 0 {
				contextMessages = append(contextMessages[:oldest], contextMessages[oldest+1:]...)
				continue
			}
		}
		batch.SelectedModel = failure.Selected
		err := w.failAnalysis(ctx, &batch, sources, failure.Error, failure.Execution)
		if ctx.Err() != nil {
			return batch, ctx.Err()
		}
		return batch, err
	}
	batch.Status, batch.FinishedAt = "completed", w.Now()
	batch.SelectedModel, batch.ResultJSON = plan.Selected, plan.ResultJSON
	batch.ReportCount, batch.VoteCount, batch.IgnoredCount = int64(len(plan.Decision.Reports)), int64(len(plan.Decision.Votes)), int64(len(plan.Decision.Ignored))
	accepted := store.ChatAnalyzerAcceptedPlan{Batch: batch, Sources: plan.Sources, Actions: plan.Actions}
	for _, message := range contextMessages {
		accepted.ContextIDs = append(accepted.ContextIDs, message.ID)
	}
	for i := range accepted.Actions {
		accepted.Actions[i].BatchID = batch.ID
		accepted.Actions[i].AcceptedAt = batch.FinishedAt
	}
	for _, source := range plan.Sources {
		if source.LastError != "" {
			batch.ErrorCount++
		}
	}
	if batch.DryRun {
		batch.WouldApply = int64(len(plan.Actions))
	}
	accepted.Batch = batch
	if err := w.Database.AcceptChatAnalyzerPlan(ctx, accepted); err != nil {
		return batch, err
	}
	if !batch.DryRun {
		var current []model.LiveVehicle
		for _, action := range accepted.Actions {
			if action.Request != nil && action.Request.TargetType == TargetVehicle {
				current = w.live(ctx, catalog)
				break
			}
		}
		stats, err := w.Effects.ApplyReady(ctx, accepted.Actions, current)
		if err != nil {
			return batch, err
		}
		batch.AppliedCount, batch.ErrorCount = stats.Applied, batch.ErrorCount+stats.Errors
		batch.IgnoredCount += stats.Expired
		if err := w.Database.SaveChatAnalyzerBatch(ctx, batch); err != nil {
			return batch, err
		}
	}
	return batch, nil
}

func (w *Worker) failAnalysis(ctx context.Context, batch *store.ChatAnalyzerBatch, messages []store.ChatAnalyzerMessage, cause error, execution ModelExecution) error {
	batch.Status, batch.FinishedAt = "failed", w.Now()
	batch.Error, batch.ErrorCount = ErrorCode(cause.Error()), int64(len(messages))
	var sourceStatus, nextAnalysisAt string
	providerOnly := ctx.Err() == nil && len(execution.Calls) > 0
	for _, call := range execution.Calls {
		providerOnly = providerOnly && (strings.HasPrefix(call.Outcome, "model_http_5") || call.Outcome == "model_request_timeout" || call.Outcome == "timeout" || call.Outcome == "model_request_failed")
	}
	if modelError, ok := cause.(*ModelError); ok {
		batch.Error = modelError.Code()
		providerOnly = providerOnly && (strings.HasPrefix(batch.Error, "model_http_5") || batch.Error == "model_provider_cooldown" || batch.Error == "model_request_timeout" || batch.Error == "timeout" || batch.Error == "model_request_failed" || batch.Error == "model_attempt_budget")
		// Provider failures cannot consume the separate three-unreadable-job allowance.
		if modelError.Code() == "model_input_capacity" || modelError.Code() == "model_output_invalid" && slices.ContainsFunc(messages, func(m store.ChatAnalyzerMessage) bool { return m.UnreadableAttempts+1 >= maxOutputAttempts }) {
			sourceStatus = "failed"
		} else if modelError.Kind == "deferred" && !modelError.RetryAt.IsZero() {
			nextAnalysisAt = modelError.RetryAt.UTC().Format(time.RFC3339Nano)
		}
	}
	if sourceStatus == "" && nextAnalysisAt == "" {
		nextAnalysisAt = batch.FinishedAt.Add(max(time.Second, w.Settings.Options.SatiksmeChatAnalyzerProcessInterval)).UTC().Format(time.RFC3339Nano)
	}

	sources := make([]store.ChatAnalyzerSourcePlan, 0, len(messages))
	for _, message := range messages {
		next := nextAnalysisAt
		if providerOnly {
			delay := 20 * time.Second
			for attempt := int64(1); attempt < message.Attempts && delay < 5*time.Minute; attempt++ {
				delay = min(2*delay, 5*time.Minute)
			}
			at := batch.FinishedAt.Add(delay)
			if modelError, ok := cause.(*ModelError); ok && modelError.RetryAt.After(at) {
				at = modelError.RetryAt
			}
			if age := w.Settings.Options.SatiksmeChatAnalyzerMaxMessageAge; age > 0 && !message.MessageDate.IsZero() && at.After(message.MessageDate.Add(age)) {
				at = message.MessageDate.Add(age)
			}
			next = at.UTC().Format(time.RFC3339Nano)
		}
		sources = append(sources, store.ChatAnalyzerSourcePlan{ID: message.ID, Attempt: message.Attempts, Status: sourceStatus, AnalysisJSON: message.AnalysisJSON, LastError: batch.Error, NextAnalysisAt: next})
	}
	finish, cancel := context.WithTimeout(context.WithoutCancel(ctx), 15*time.Second)
	defer cancel()
	return w.Database.FailChatAnalyzerAnalysis(finish, *batch, sources)
}

func (w *Worker) Once(ctx context.Context) (Pass, error) {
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
	var nextCollect time.Time
	nextProcess := w.Settings.WindowOpen(w.Now())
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
		if !now.Before(nextCollect) {
			count, err := w.Collect(ctx)
			if err != nil {
				log.Print("private analyzer collection failed")
			} else if count > 0 {
				event := w.Settings.WindowOpen(w.Now())
				if nextProcess.IsZero() || event.Before(nextProcess) {
					nextProcess = event
				}
			}
			nextCollect = w.Now().Add(w.Settings.Options.SatiksmeChatAnalyzerPollInterval)
			var flood *telegramFloodWait
			if errors.As(err, &flood) {
				until := w.Now().Add(time.Duration(flood.seconds+1) * time.Second)
				if until.After(nextCollect) {
					nextCollect = until
				}
			}
		}
		now = w.Now()
		if open := w.Settings.WindowOpen(now); now.Before(open) {
			nextProcess = open
		}
		if !now.Before(nextProcess) {
			pass, err := w.ProcessPending(ctx)
			if err != nil {
				log.Print("private analyzer processing failed")
				pass = Pass{}
			}
			now = w.Now()
			nextProcess = w.Settings.WindowOpen(now.Add(w.Settings.Options.SatiksmeChatAnalyzerPollInterval))
			if pass.Batch != nil && pass.Batch.MessageCount > 0 {
				nextProcess = w.Settings.WindowOpen(now)
			}
			if pass.RetryAt.After(now) {
				nextProcess = w.Settings.WindowOpen(pass.RetryAt)
			}
		}
		delay = w.Settings.Delay(now, nextCollect, nextProcess)
	}
}
