package chatanalyzer

import (
	"context"
	"crypto/sha256"
	"encoding/hex"
	"errors"
	"fmt"
	"sort"
	"strings"
	"time"

	"satiksmebot/internal/config"
	"satiksmebot/internal/model"
	"satiksmebot/internal/reports"
	"satiksmebot/internal/store"
)

// Effects owns claims and delegates reports/votes to their existing transaction owner.
// The public service remains the sole durable outbox sender.
type Effects struct {
	Database *store.SpacetimeStore
	Reports  *reports.Service
	Options  config.Config
	Now      func() time.Time
}

type EffectStats struct{ Expired, WouldApply, Applied, Errors int64 }
type appliedDecision struct{ actionID, targetKey, incidentID string }
type reportResultApplicationError struct{ message string }

func (e *reportResultApplicationError) Error() string { return e.message }

var errSourceExpired = errors.New("message exceeded processing age limit")

func reportResultError(result model.ReportResult) error {
	if result.Accepted {
		return nil
	}
	message := "report was not accepted"
	if result.Deduped {
		message = "duplicate report"
	} else if result.RateLimited {
		message = "rate limited: " + result.Reason
	}
	return &reportResultApplicationError{message}
}

func (e *Effects) checkTarget(ctx context.Context, sources []BatchItem, target validatedTarget, now time.Time) error {
	if _, err := reporterUserID(sources[0].Message); err != nil {
		return err
	}
	if target.dedupeKey == "" {
		return nil
	}
	count, err := e.Database.CountChatAnalyzerAppliedByTargetSince(ctx, target.dedupeKey, now.Add(-5*time.Minute))
	if err != nil {
		return err
	}
	if count > 0 {
		return fmt.Errorf("target duplicate window")
	}
	return nil
}

func uncertainOutcome(analysis string, err error) batchMessageOutcome {
	return batchMessageOutcome{status: "uncertain", analysisJSON: analysis, lastError: err.Error()}
}

func (e *Effects) signal(ctx context.Context, catalog *model.Catalog, sources []BatchItem, decision Decision, target *validatedTarget, batchID, analysis string, now time.Time, stats *EffectStats) batchMessageOutcome {
	if e.Options.SatiksmeChatAnalyzerDryRun {
		stats.WouldApply++
		return batchMessageOutcome{status: "dry_run", analysisJSON: analysis, appliedTargetKey: target.dedupeKey}
	}
	applied, err := e.applyClaimed(ctx, catalog, sources, decision, *target, batchID, analysis, now)
	if err != nil {
		if errors.Is(err, errSourceExpired) {
			stats.Expired += int64(len(sources))
			return batchMessageOutcome{status: "ignored", analysisJSON: batchOutcomeJSON("", "ignored", err.Error(), nil)}
		}
		stats.Errors++
		var rejected *reportResultApplicationError
		var limited *reports.RateLimitError
		if errors.As(err, &rejected) || errors.As(err, &limited) {
			return uncertainOutcome(analysis, err)
		}
		return batchMessageOutcome{status: "pending", analysisJSON: analysis, appliedActionID: applied.actionID, appliedTargetKey: applied.targetKey, lastError: err.Error()}
	}
	stats.Applied++
	target.dedupeKey, target.incidentID = applied.targetKey, applied.incidentID
	return batchMessageOutcome{status: "applied", analysisJSON: analysis, appliedActionID: applied.actionID, appliedTargetKey: applied.targetKey}
}

func (e *Effects) applyClaimed(ctx context.Context, catalog *model.Catalog, sources []BatchItem, decision Decision, target validatedTarget, batchID, analysis string, now time.Time) (appliedDecision, error) {
	applied := appliedDecision{chatAnalyzerActionID(batchID, decision, target, sources), target.dedupeKey, target.incidentID}
	if len(sources) == 0 {
		return applied, fmt.Errorf("source messages are required")
	}
	for _, source := range sources {
		if strings.TrimSpace(source.Message.ID) == "" {
			return applied, fmt.Errorf("source message identity is required")
		}
		err := e.Database.MarkChatAnalyzerMessageProcessed(ctx, store.ChatAnalyzerMessageOutcome{
			ID: source.Message.ID, Status: "pending", AnalysisJSON: analysisJSONWithProcessingAttempt(analysis, int(nextMessageProcessingAttempt(source.Message))),
			AppliedActionID: applied.actionID, AppliedTargetKey: target.dedupeKey, BatchID: batchID, ProcessedAt: now,
		})
		if err != nil {
			return applied, fmt.Errorf("persist report action claim: %w", err)
		}
	}
	if age := e.Options.SatiksmeChatAnalyzerMaxMessageAge; age > 0 {
		cutoff := e.Now().UTC().Add(-age)
		for _, source := range sources {
			if at := source.Message.MessageDate; !at.IsZero() && at.Before(cutoff) {
				return applied, errSourceExpired
			}
		}
	}
	return e.applyDecision(ctx, catalog, sources[0].Message, decision, target, applied.actionID, earliestSourceMessageDate(sources), now)
}

func (e *Effects) applyDecision(ctx context.Context, catalog *model.Catalog, item store.ChatAnalyzerMessage, decision Decision, target validatedTarget, actionID string, since, now time.Time) (appliedDecision, error) {
	applied := appliedDecision{strings.TrimSpace(actionID), target.dedupeKey, target.incidentID}
	user, err := reporterUserID(item)
	if err != nil {
		return applied, err
	}
	if since.IsZero() {
		since = item.MessageDate
	}
	options := reports.SubmitOptions{Source: model.IncidentVoteSourceTelegramChat, IdempotencyID: applied.actionID, IdempotencyKey: item.ID, IdempotencySince: since}
	ongoing := decision.Action == ActionSighting || decision.Action == ActionNotice || decision.Action == ActionConfirmation
	if decision.TargetType == TargetStop && ongoing {
		result, sighting, err := e.Reports.SubmitStopSightingWithOptions(ctx, user, target.stop.ID, now, options)
		if err != nil {
			return applied, err
		}
		if err = reportResultError(result); err != nil {
			return applied, err
		}
		if sighting == nil {
			return applied, fmt.Errorf("accepted stop report did not return a sighting")
		}
		return appliedDecision{sighting.ID, "sighting:stop:" + strings.TrimSpace(sighting.StopID), result.IncidentID}, nil
	}
	if decision.TargetType == TargetVehicle && ongoing {
		v := target.vehicle
		input := model.VehicleReportInput{PublicVehicleID: v.PublicVehicleID, Mode: v.Mode, RouteLabel: v.RouteLabel, Direction: v.Direction, Destination: v.Destination, DepartureSeconds: v.DepartureSeconds, LiveRowID: v.LiveRowID}
		if v.PublicVehicleID != "" {
			input.Latitude = &v.Latitude
			input.Longitude = &v.Longitude
		}
		result, sighting, err := e.Reports.SubmitVehicleSightingWithOptions(ctx, user, input, now, options)
		if err != nil {
			return applied, err
		}
		if err = reportResultError(result); err != nil {
			return applied, err
		}
		if sighting == nil {
			return applied, fmt.Errorf("accepted vehicle report did not return a sighting")
		}
		scope := reports.VehicleScopeKey(model.VehicleReportInput{PublicVehicleID: sighting.PublicVehicleID, Mode: sighting.Mode, RouteLabel: sighting.RouteLabel, Direction: sighting.Direction, Destination: sighting.Destination, DepartureSeconds: sighting.DepartureSeconds, LiveRowID: sighting.LiveRowID})
		return appliedDecision{sighting.ID, "sighting:vehicle:" + scope, result.IncidentID}, nil
	}
	if decision.TargetType == TargetArea && ongoing {
		a := target.area
		result, report, err := e.Reports.SubmitAreaReportWithOptions(ctx, user, model.AreaReportInput{Latitude: a.Latitude, Longitude: a.Longitude, RadiusMeters: areaRadiusForConfidence(a.RadiusMeters, decision.Confidence), Description: areaPublicDescription(a)}, now, options)
		if err != nil {
			return applied, err
		}
		if err = reportResultError(result); err != nil {
			return applied, err
		}
		if report == nil {
			return applied, fmt.Errorf("accepted area report did not return a report")
		}
		scope := strings.ToLower(strings.TrimSpace(report.ScopeKey))
		opaque := false
		if len(scope) == 12 && strings.HasPrefix(scope, "pub-") {
			_, parseErr := hex.DecodeString(scope[4:])
			opaque = parseErr == nil
		}
		if scope == "" || opaque {
			scope = reports.AreaScopeKey(model.AreaReportInput{Latitude: report.Latitude, Longitude: report.Longitude, RadiusMeters: report.RadiusMeters, Description: report.Description})
		}
		return appliedDecision{report.ID, "sighting:area:" + scope, result.IncidentID}, nil
	}
	value := model.IncidentVoteOngoing
	switch decision.Action {
	case ActionConfirmation:
	case ActionDenial, ActionCleared:
		value = model.IncidentVoteCleared
	default:
		return applied, fmt.Errorf("unsupported validated action %q for target %q", decision.Action, decision.TargetType)
	}
	if applied.actionID == "" {
		applied.actionID = item.ID
	}
	_, err = e.Reports.RecordIncidentVoteFromSource(ctx, catalog, target.incidentID, user, value, model.IncidentVoteSourceTelegramChat, applied.actionID, now)
	return applied, err
}

func (e *Effects) Evaluate(ctx context.Context, catalog *model.Catalog, incidents []model.IncidentSummary, items []BatchItem, decision BatchDecision, batchID string, now time.Time) (map[int64]batchMessageOutcome, EffectStats, error) {
	outcomes := make(map[int64]batchMessageOutcome)
	stats := EffectStats{}
	byID := make(map[int64]BatchItem, len(items))
	for _, item := range items {
		byID[item.Message.MessageID] = item
	}
	refs := make(map[string]batchReportRef)
	for _, report := range decision.Reports {
		if err := ctx.Err(); err != nil {
			return nil, stats, err
		}
		sources, candidates, err := batchSourcesAndCandidates(byID, report.SourceMessageIDs)
		if err != nil {
			stats.Errors++
			continue
		}
		d, err := normalizeDecision(Decision{Action: report.Action, TargetType: report.TargetType, TargetID: report.TargetID, Confidence: report.Confidence, Language: report.Language, Reason: report.Reason})
		if err == nil && d.Action != ActionSighting && d.Action != ActionNotice && d.Action != ActionConfirmation {
			err = fmt.Errorf("report action %q is not publishable as an ongoing incident signal", d.Action)
		}
		if err == nil && d.Confidence < confidenceThresholdForReport(d, e.Options.SatiksmeChatAnalyzerMinConfidence) {
			err = fmt.Errorf("low confidence")
		}
		if err == nil && d.Action == ActionConfirmation {
			if target, activeErr := validateActiveIncident(d.TargetID, incidents, d.Action); activeErr == nil {
				analysis := batchOutcomeJSON(batchID, "vote", "incident confirmation returned as report", report)
				if err = e.checkTarget(ctx, sources, target, now); err != nil {
					stats.Errors++
					markSources(outcomes, sources, uncertainOutcome(analysis, err))
				} else {
					d.TargetType = TargetIncident
					d.TargetID = target.incidentID
					markSources(outcomes, sources, e.signal(ctx, catalog, sources, d, &target, batchID, analysis, now, &stats))
				}
				continue
			}
		}
		analysis := batchOutcomeJSON(batchID, "report", "", report)
		var target validatedTarget
		if err == nil {
			target, err = validateTarget(d, candidates)
		}
		if err == nil && d.TargetType == TargetStop && ambiguousStopReportNeedsArea(sources[0].Message.Text, target.stop, candidates) {
			err = fmt.Errorf("ambiguous stop name should use area target")
		}
		if err == nil {
			err = e.checkTarget(ctx, sources, target, now)
		}
		if err != nil {
			stats.Errors++
			markSources(outcomes, sources, uncertainOutcome(analysis, err))
			continue
		}
		outcome := e.signal(ctx, catalog, sources, d, &target, batchID, analysis, now, &stats)
		if (outcome.status == "applied" || outcome.status == "dry_run") && strings.TrimSpace(report.ID) != "" {
			refs[strings.TrimSpace(report.ID)] = batchReportRef{target.incidentID, target.dedupeKey, append([]int64(nil), report.SourceMessageIDs...), sourceCandidateContext(sources)}
		}
		markSources(outcomes, sources, outcome)
	}
	for _, vote := range decision.Votes {
		if err := ctx.Err(); err != nil {
			return nil, stats, err
		}
		sources, candidates, err := batchSourcesAndCandidates(byID, vote.SourceMessageIDs)
		if err != nil {
			stats.Errors++
			continue
		}
		d := Decision{Action: strings.ToLower(strings.TrimSpace(vote.Action)), TargetType: strings.ToLower(strings.TrimSpace(vote.TargetType)), TargetID: strings.TrimSpace(vote.TargetID), Confidence: vote.Confidence, Language: vote.Language, Reason: vote.Reason}
		clean := sourcesContainNoInspectionStatus(sources)
		if clean && d.Action == ActionConfirmation {
			d.Action = ActionCleared
		}
		analysis := batchOutcomeJSON(batchID, "vote", "", vote)
		if d.Action != ActionConfirmation && d.Action != ActionDenial && d.Action != ActionCleared {
			stats.Errors++
			markSources(outcomes, sources, uncertainOutcome(analysis, fmt.Errorf("unsupported vote action %q", d.Action)))
			continue
		}
		if clean && isClearAction(d.Action) && !cleanVoteHasGroundedTarget(sources, d, incidents, refs) {
			markSources(outcomes, sources, batchMessageOutcome{status: "ignored", analysisJSON: batchOutcomeJSON(batchID, "ignored", "clean message without matching active incident", vote), lastError: "clean message without matching active incident"})
			continue
		}
		var target validatedTarget
		if d.Confidence < confidenceThresholdForVote(d, e.Options.SatiksmeChatAnalyzerMinConfidence, clean) {
			err = fmt.Errorf("low confidence")
		} else {
			switch d.TargetType {
			case TargetIncident:
				target, err = validateActiveIncident(d.TargetID, incidents, d.Action)
			case "report":
				ref, ok := refs[d.TargetID]
				if !ok {
					err = fmt.Errorf("referenced report was not validated")
				} else {
					target = validatedTarget{incidentID: ref.incidentID, dedupeKey: ongoingVoteDedupeKey(ref.incidentID)}
				}
			default:
				d.TargetType = TargetIncident
				target, err = validateTarget(d, candidates)
			}
		}
		if err == nil {
			err = e.checkTarget(ctx, sources, target, now)
		}
		if err != nil {
			stats.Errors++
			markSources(outcomes, sources, uncertainOutcome(analysis, err))
			continue
		}
		d.TargetType = TargetIncident
		d.TargetID = target.incidentID
		markSources(outcomes, sources, e.signal(ctx, catalog, sources, d, &target, batchID, analysis, now, &stats))
	}
	for _, ignored := range decision.Ignored {
		if _, ok := byID[ignored.MessageID]; ok {
			if _, exists := outcomes[ignored.MessageID]; !exists {
				outcomes[ignored.MessageID] = batchMessageOutcome{status: "ignored", analysisJSON: batchOutcomeJSON(batchID, "ignored", ignored.Reason, ignored), lastError: strings.TrimSpace(ignored.Reason)}
			}
		}
	}
	for _, item := range items {
		if err := ctx.Err(); err != nil {
			return nil, stats, err
		}
		if _, ok := outcomes[item.Message.MessageID]; ok || omittedSignalNearDecidedOutcome(item, items, outcomes) {
			continue
		}
		d, ok := fallbackOmittedSignalDecision(item)
		if !ok {
			continue
		}
		report := BatchReportDecision{ID: fmt.Sprintf("fallback-%d", item.Message.MessageID), Action: d.Action, TargetType: d.TargetType, TargetID: d.TargetID, Confidence: d.Confidence, Reason: d.Reason, SourceMessageIDs: []int64{item.Message.MessageID}}
		analysis := batchOutcomeJSON(batchID, "report", "fallback for omitted transport signal", report)
		target, err := validateTarget(d, item.Candidates)
		if err == nil {
			err = e.checkTarget(ctx, []BatchItem{item}, target, now)
		}
		if err != nil {
			stats.Errors++
			outcomes[item.Message.MessageID] = uncertainOutcome(analysis, err)
			continue
		}
		outcomes[item.Message.MessageID] = e.signal(ctx, catalog, []BatchItem{item}, d, &target, batchID, analysis, now, &stats)
	}
	return outcomes, stats, ctx.Err()
}

func chatAnalyzerActionID(batchID string, decision Decision, target validatedTarget, sources []BatchItem) string {
	identities := make([]string, 0, len(sources))
	for _, source := range sources {
		id := strings.TrimSpace(source.Message.ID)
		if id == "" {
			id = fmt.Sprintf("%s:%d", strings.TrimSpace(source.Message.ChatID), source.Message.MessageID)
		}
		identities = append(identities, id)
	}
	sort.Strings(identities)
	payload := strings.Join([]string{"satiksme-chat-action-v1", strings.TrimSpace(batchID), strings.TrimSpace(decision.Action), strings.TrimSpace(decision.TargetType), strings.TrimSpace(decision.TargetID), strings.TrimSpace(target.incidentID), strings.TrimSpace(target.dedupeKey), strings.Join(identities, "\x00")}, "\x00")
	sum := sha256.Sum256([]byte(payload))
	return chatAnalyzerActionIDPrefix + hex.EncodeToString(sum[:12])
}

func earliestSourceMessageDate(sources []BatchItem) time.Time {
	var earliest time.Time
	for _, source := range sources {
		at := source.Message.MessageDate.UTC()
		if at.IsZero() {
			at = source.Message.ReceivedAt.UTC()
		}
		if !at.IsZero() && (earliest.IsZero() || at.Before(earliest)) {
			earliest = at
		}
	}
	return earliest
}
