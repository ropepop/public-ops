package chatanalyzer

import (
	"encoding/json"
	"fmt"
	"satiksmebot/internal/model"
	"satiksmebot/internal/reports"
	"satiksmebot/internal/store"
	"strings"
	"time"
)

const chatAnalyzerActionIDPrefix = "chat-action-"
const clearActionMinConfidence = 0.94
const sameReportClearMinConfidence = 0.90
const areaReportMinConfidence = 0.80

type batchMessageOutcome struct {
	status           string
	analysisJSON     string
	appliedActionID  string
	appliedTargetKey string
	lastError        string
}

type batchReportRef struct {
	incidentID       string
	dedupeKey        string
	sourceMessageIDs []int64
	sourceCandidates CandidateContext
}

type validatedTarget struct {
	stop       StopCandidate
	vehicle    VehicleCandidate
	area       AreaCandidate
	incidentID string
	dedupeKey  string
}

func areaRadiusForConfidence(base int, confidence float64) int {
	radius := base
	if radius <= 0 {
		radius = 250
	}
	if confidence < 0.88 && radius < 500 {
		radius = 500
	} else if confidence < 0.94 && radius < 250 {
		radius = 250
	}
	if radius > 500 {
		radius = 500
	}
	return radius
}

func areaReportDescription(text, fallback string) string {
	clean := strings.Join(strings.Fields(strings.TrimSpace(text)), " ")
	if clean == "" {
		clean = strings.Join(strings.Fields(strings.TrimSpace(fallback)), " ")
	}
	if clean == "" {
		return "approximate inspection area"
	}
	runes := []rune(clean)
	if len(runes) <= 160 {
		return clean
	}
	return string(runes[:157]) + "..."
}

func areaPublicDescription(area AreaCandidate) string {
	label := strings.Join(strings.Fields(strings.TrimSpace(area.Label)), " ")
	if label == "" && len(area.Anchors) > 0 {
		anchors := make([]string, 0, len(area.Anchors))
		for _, anchor := range area.Anchors {
			if clean := strings.Join(strings.Fields(strings.TrimSpace(anchor)), " "); clean != "" {
				anchors = append(anchors, clean)
			}
		}
		if len(anchors) > 0 {
			label = "near " + strings.Join(anchors, " / ")
		}
	}
	return areaReportDescription(label, "approximate inspection area")
}

func confidenceThresholdForAction(action string, minConfidence float64) float64 {
	if minConfidence <= 0 {
		minConfidence = 0.82
	}
	if isClearAction(action) {
		if minConfidence > clearActionMinConfidence {
			return minConfidence
		}
		return clearActionMinConfidence
	}
	return minConfidence
}

func confidenceThresholdForReport(decision Decision, minConfidence float64) float64 {
	threshold := confidenceThresholdForAction(decision.Action, minConfidence)
	if strings.ToLower(strings.TrimSpace(decision.TargetType)) == TargetArea && threshold > areaReportMinConfidence {
		return areaReportMinConfidence
	}
	return threshold
}

func confidenceThresholdForVote(decision Decision, minConfidence float64, cleanStatus bool) float64 {
	threshold := confidenceThresholdForAction(decision.Action, minConfidence)
	if cleanStatus &&
		isClearAction(decision.Action) &&
		strings.ToLower(strings.TrimSpace(decision.TargetType)) == "report" &&
		threshold > sameReportClearMinConfidence {
		return sameReportClearMinConfidence
	}
	return threshold
}

func isClearAction(action string) bool {
	switch strings.ToLower(strings.TrimSpace(action)) {
	case ActionCleared, ActionDenial:
		return true
	default:
		return false
	}
}

func sourcesContainNoInspectionStatus(sources []BatchItem) bool {
	for _, source := range sources {
		if looksLikeNoInspectionStatus(source.Message.Text) {
			return true
		}
	}
	return false
}

func looksLikeNoInspectionStatus(text string) bool {
	clean := normalizeText(text)
	if clean == "" {
		return false
	}
	tokens := strings.Fields(clean)
	dirty := map[string]struct{}{
		"dirty":   {},
		"griazno": {},
		"grjazno": {},
		"netirs":  {},
		"netira":  {},
		"netiru":  {},
		"netiri":  {},
		"netiras": {},
	}
	for _, token := range tokens {
		if _, ok := dirty[token]; ok {
			return false
		}
	}
	for _, token := range tokens {
		switch token {
		case "clean", "tirs", "tira", "tiri", "tiras", "chisto", "cisto", "ok", "good", "gud":
			return true
		case "gone", "prom", "aizbrauca", "aizbrauc", "aizgaja", "aiziet", "izkapa", "izkap", "visli", "vysli", "uehal", "uehali", "usli":
			return true
		case "empty", "pusto", "pusts", "tukss", "tuksa":
			return true
		}
		if strings.HasPrefix(token, "cist") {
			return true
		}
	}
	return noControlPhrase(tokens)
}

func noControlPhrase(tokens []string) bool {
	hasAbsent := false
	hasControl := false
	for _, token := range tokens {
		switch token {
		case "no", "not", "nav", "bez", "net", "netu":
			hasAbsent = true
		}
		if strings.HasPrefix(token, "kontrol") ||
			strings.HasPrefix(token, "controller") ||
			strings.HasPrefix(token, "inspection") ||
			strings.HasPrefix(token, "parbaud") {
			hasControl = true
		}
	}
	return hasAbsent && hasControl
}

func cleanVoteHasGroundedTarget(sources []BatchItem, decision Decision, incidents []model.IncidentSummary, reportRefs map[string]batchReportRef) bool {
	switch strings.ToLower(strings.TrimSpace(decision.TargetType)) {
	case TargetIncident:
		_, err := validateActiveIncident(decision.TargetID, incidents, decision.Action)
		return err == nil
	case "report":
		ref, ok := reportRefs[strings.TrimSpace(decision.TargetID)]
		if !ok {
			return false
		}
		return cleanVoteReferencesReport(sources, ref)
	default:
		return false
	}
}

func cleanVoteReferencesReport(sources []BatchItem, ref batchReportRef) bool {
	reportSourceIDs := make(map[int64]struct{}, len(ref.sourceMessageIDs))
	for _, id := range ref.sourceMessageIDs {
		reportSourceIDs[id] = struct{}{}
	}
	for _, source := range sources {
		if source.Message.ReplyToMessageID != 0 {
			if _, ok := reportSourceIDs[source.Message.ReplyToMessageID]; ok {
				return true
			}
		}
		if candidateContextsOverlap(source.Candidates, ref.sourceCandidates) {
			return true
		}
	}
	return false
}

func sourceCandidateContext(sources []BatchItem) CandidateContext {
	var candidates CandidateContext
	for _, source := range sources {
		candidates.Stops = append(candidates.Stops, source.Candidates.Stops...)
		candidates.Vehicles = append(candidates.Vehicles, source.Candidates.Vehicles...)
		candidates.Areas = append(candidates.Areas, source.Candidates.Areas...)
		candidates.Incidents = append(candidates.Incidents, source.Candidates.Incidents...)
	}
	return dedupeCandidates(candidates)
}

func candidateContextsOverlap(left, right CandidateContext) bool {
	if stopCandidatesOverlap(left.Stops, right.Stops) {
		return true
	}
	if vehicleCandidatesOverlap(left.Vehicles, right.Vehicles) {
		return true
	}
	if areaCandidatesOverlap(left.Areas, right.Areas) {
		return true
	}
	if incidentCandidatesOverlap(left.Incidents, right.Incidents) {
		return true
	}
	return false
}

func stopCandidatesOverlap(left, right []StopCandidate) bool {
	seen := make(map[string]struct{}, len(left))
	for _, item := range left {
		if item.Score <= 0 {
			continue
		}
		if id := strings.TrimSpace(item.ID); id != "" {
			seen[id] = struct{}{}
		}
	}
	for _, item := range right {
		if item.Score <= 0 {
			continue
		}
		if _, ok := seen[strings.TrimSpace(item.ID)]; ok {
			return true
		}
	}
	return false
}

func vehicleCandidatesOverlap(left, right []VehicleCandidate) bool {
	seen := make(map[string]struct{}, len(left))
	for _, item := range left {
		if item.Score <= 0 {
			continue
		}
		if id := strings.TrimSpace(item.ID); id != "" {
			seen[id] = struct{}{}
		}
	}
	for _, item := range right {
		if item.Score <= 0 {
			continue
		}
		if _, ok := seen[strings.TrimSpace(item.ID)]; ok {
			return true
		}
	}
	return false
}

func areaCandidatesOverlap(left, right []AreaCandidate) bool {
	seen := make(map[string]struct{}, len(left))
	for _, item := range left {
		if item.Score <= 0 {
			continue
		}
		if id := strings.TrimSpace(item.ID); id != "" {
			seen[id] = struct{}{}
		}
	}
	for _, item := range right {
		if item.Score <= 0 {
			continue
		}
		if _, ok := seen[strings.TrimSpace(item.ID)]; ok {
			return true
		}
	}
	return false
}

func incidentCandidatesOverlap(left, right []IncidentCandidate) bool {
	seen := make(map[string]struct{}, len(left))
	for _, item := range left {
		if item.Score <= 0 {
			continue
		}
		if id := strings.TrimSpace(item.ID); id != "" {
			seen[id] = struct{}{}
		}
	}
	for _, item := range right {
		if item.Score <= 0 {
			continue
		}
		if _, ok := seen[strings.TrimSpace(item.ID)]; ok {
			return true
		}
	}
	return false
}

func fallbackOmittedSignalDecision(item BatchItem) (Decision, bool) {
	text := item.Message.Text
	if !looksLikeTransportSignal(text) || looksLikeNoInspectionStatus(text) {
		return Decision{}, false
	}
	if len(item.Candidates.Vehicles) > 0 && item.Candidates.Vehicles[0].Score >= 20 {
		return Decision{
			Action:     ActionSighting,
			TargetType: TargetVehicle,
			TargetID:   item.Candidates.Vehicles[0].ID,
			Confidence: 0.90,
			Reason:     "fallback for omitted transport signal",
		}, true
	}
	if len(item.Candidates.Areas) > 0 && item.Candidates.Areas[0].Score >= 20 {
		return Decision{
			Action:     ActionSighting,
			TargetType: TargetArea,
			TargetID:   item.Candidates.Areas[0].ID,
			Confidence: 0.90,
			Reason:     "fallback for omitted transport signal",
		}, true
	}
	if len(item.Candidates.Stops) > 0 && item.Candidates.Stops[0].Score >= 20 {
		stop := item.Candidates.Stops[0]
		if ambiguousStopReportNeedsArea(text, stop, item.Candidates) {
			for _, area := range item.Candidates.Areas {
				if area.Score >= 20 {
					return Decision{
						Action:     ActionSighting,
						TargetType: TargetArea,
						TargetID:   area.ID,
						Confidence: 0.90,
						Reason:     "fallback for omitted transport signal",
					}, true
				}
			}
			return Decision{}, false
		}
		return Decision{
			Action:     ActionSighting,
			TargetType: TargetStop,
			TargetID:   stop.ID,
			Confidence: 0.90,
			Reason:     "fallback for omitted transport signal",
		}, true
	}
	return Decision{}, false
}

func validateUniqueBatchDecisionSources(items []BatchItem, decision BatchDecision) error {
	batchIDs := make(map[int64]struct{}, len(items))
	for _, item := range items {
		messageID := item.Message.MessageID
		if _, exists := batchIDs[messageID]; exists {
			return fmt.Errorf("batch contains duplicate source message %d", messageID)
		}
		batchIDs[messageID] = struct{}{}
	}

	claimedBy := make(map[int64]string, len(items))
	claim := func(messageID int64, location string) error {
		if _, exists := batchIDs[messageID]; !exists {
			return fmt.Errorf("%s references source message %d outside the batch", location, messageID)
		}
		if previous, exists := claimedBy[messageID]; exists {
			return fmt.Errorf("source message %d appears more than once (%s and %s)", messageID, previous, location)
		}
		claimedBy[messageID] = location
		return nil
	}

	for reportIndex, report := range decision.Reports {
		if len(report.SourceMessageIDs) == 0 {
			return fmt.Errorf("report %d has no source messages", reportIndex)
		}
		for sourceIndex, messageID := range report.SourceMessageIDs {
			if err := claim(messageID, fmt.Sprintf("report %d source %d", reportIndex, sourceIndex)); err != nil {
				return err
			}
		}
	}
	for voteIndex, vote := range decision.Votes {
		if len(vote.SourceMessageIDs) == 0 {
			return fmt.Errorf("vote %d has no source messages", voteIndex)
		}
		for sourceIndex, messageID := range vote.SourceMessageIDs {
			if err := claim(messageID, fmt.Sprintf("vote %d source %d", voteIndex, sourceIndex)); err != nil {
				return err
			}
		}
	}
	for ignoredIndex, ignored := range decision.Ignored {
		if err := claim(ignored.MessageID, fmt.Sprintf("ignored %d", ignoredIndex)); err != nil {
			return err
		}
	}
	return nil
}

func omittedSignalNearDecidedOutcome(target BatchItem, items []BatchItem, outcomes map[int64]batchMessageOutcome) bool {
	for _, item := range items {
		if item.Message.MessageID == target.Message.MessageID {
			continue
		}
		outcome, ok := outcomes[item.Message.MessageID]
		if !ok {
			continue
		}
		if outcome.status != "applied" && outcome.status != "dry_run" {
			continue
		}
		if nearbyForLocationReasoning(target.Message, item.Message) {
			return true
		}
	}
	return false
}

func locationReasoningItems(items []BatchItem, decision BatchDecision) ([]BatchItem, []int64) {
	if len(items) == 0 {
		return nil, nil
	}
	recheck := locationReasoningMessageIDs(items, decision)
	if len(recheck) == 0 {
		return items, nil
	}
	out := append([]BatchItem(nil), items...)
	for i := range out {
		if _, ok := recheck[out[i].Message.MessageID]; !ok {
			continue
		}
		out[i].Candidates = locationReasoningCandidates(out, i)
	}
	ids := make([]int64, 0, len(recheck))
	for _, item := range out {
		if _, ok := recheck[item.Message.MessageID]; ok {
			ids = append(ids, item.Message.MessageID)
		}
	}
	return out, ids
}

func locationReasoningMessageIDs(items []BatchItem, decision BatchDecision) map[int64]struct{} {
	decided := make(map[int64]struct{})
	for _, report := range decision.Reports {
		for _, id := range report.SourceMessageIDs {
			if shouldRecheckReportLocation(items, id, report) {
				continue
			}
			decided[id] = struct{}{}
		}
	}
	for _, vote := range decision.Votes {
		for _, id := range vote.SourceMessageIDs {
			decided[id] = struct{}{}
		}
	}
	recheck := make(map[int64]struct{})
	for _, ignored := range decision.Ignored {
		reason := strings.ToLower(strings.TrimSpace(ignored.Reason))
		if strings.Contains(reason, "vague") ||
			strings.Contains(reason, "location") ||
			strings.Contains(reason, "ambiguous") ||
			strings.Contains(reason, "unclear") ||
			strings.Contains(reason, "target") ||
			strings.Contains(reason, "place") {
			recheck[ignored.MessageID] = struct{}{}
		}
		decided[ignored.MessageID] = struct{}{}
	}
	for _, item := range items {
		if _, ok := decided[item.Message.MessageID]; ok {
			continue
		}
		if looksLikeTransportSignal(item.Message.Text) {
			recheck[item.Message.MessageID] = struct{}{}
		}
	}
	return recheck
}

func shouldRecheckReportLocation(items []BatchItem, messageID int64, report BatchReportDecision) bool {
	targetType := strings.ToLower(strings.TrimSpace(report.TargetType))
	if targetType == TargetArea {
		return false
	}
	if report.Confidence > 0 && report.Confidence < 0.88 {
		return true
	}
	reason := strings.ToLower(strings.TrimSpace(report.Reason))
	if strings.Contains(reason, "vague") ||
		strings.Contains(reason, "approx") ||
		strings.Contains(reason, "between") ||
		strings.Contains(reason, "ambiguous") ||
		strings.Contains(reason, "unclear") {
		return true
	}
	for _, item := range items {
		if item.Message.MessageID != messageID {
			continue
		}
		if targetType != TargetStop {
			return false
		}
		stop, ok := findStopCandidate(report.TargetID, item.Candidates.Stops)
		if !ok {
			return false
		}
		return (looksLikeApproximateAreaText(item.Message.Text) && len(item.Candidates.Areas) > 0) ||
			ambiguousStopReportNeedsArea(item.Message.Text, stop, item.Candidates)
	}
	return false
}

func ambiguousStopReportNeedsArea(text string, stop StopCandidate, candidates CandidateContext) bool {
	group := sameNameStopCandidates(stop, candidates.Stops)
	if len(group) < 2 {
		return false
	}
	if !hasSameNameAreaCandidate(stop, candidates.Areas) {
		return false
	}
	return !stopReportDisambiguatedByText(text, stop, group)
}

func findStopCandidate(id string, stops []StopCandidate) (StopCandidate, bool) {
	clean := strings.TrimSpace(id)
	for _, stop := range stops {
		if strings.TrimSpace(stop.ID) == clean {
			return stop, true
		}
	}
	return StopCandidate{}, false
}

func sameNameStopCandidates(stop StopCandidate, stops []StopCandidate) []StopCandidate {
	key := stopNameKey(stop.Name)
	if key == "" {
		return nil
	}
	out := make([]StopCandidate, 0, len(stops))
	for _, candidate := range stops {
		if stopNameKey(candidate.Name) == key {
			out = append(out, candidate)
		}
	}
	return out
}

func hasSameNameAreaCandidate(stop StopCandidate, areas []AreaCandidate) bool {
	id := "name:" + strings.ReplaceAll(stopNameKey(stop.Name), " ", "-")
	for _, area := range areas {
		if strings.TrimSpace(area.ID) == id {
			return true
		}
	}
	return false
}

func stopReportDisambiguatedByText(text string, stop StopCandidate, group []StopCandidate) bool {
	normalized := normalizeText(text)
	routes := routeLabelsFromText(normalized)
	for route := range routes {
		matches := 0
		selected := false
		for _, candidate := range group {
			if stopHasRoute(candidate, route) {
				matches++
				if candidate.ID == stop.ID {
					selected = true
				}
			}
		}
		if matches == 1 && selected {
			return true
		}
	}
	for mode := range mentionedModes(normalized) {
		matches := 0
		selected := false
		for _, candidate := range group {
			if stopHasMode(candidate, mode) {
				matches++
				if candidate.ID == stop.ID {
					selected = true
				}
			}
		}
		if matches == 1 && selected {
			return true
		}
	}
	return false
}

func stopHasRoute(stop StopCandidate, route string) bool {
	for _, label := range stop.RouteLabels {
		if normalizeRouteLabel(label) == route {
			return true
		}
	}
	return false
}

func mentionedModes(normalizedText string) map[string]struct{} {
	out := make(map[string]struct{})
	if strings.Contains(normalizedText, "tram") || strings.Contains(normalizedText, "tramv") {
		out["tram"] = struct{}{}
	}
	if strings.Contains(normalizedText, "trol") {
		out["trol"] = struct{}{}
	}
	if strings.Contains(normalizedText, "bus") || strings.Contains(normalizedText, "autobus") || strings.Contains(normalizedText, "avtobus") {
		out["bus"] = struct{}{}
	}
	return out
}

func stopHasMode(stop StopCandidate, mode string) bool {
	for _, candidate := range stop.Modes {
		if strings.Contains(strings.ToLower(strings.TrimSpace(candidate)), mode) {
			return true
		}
	}
	return false
}

func locationReasoningCandidates(items []BatchItem, index int) CandidateContext {
	merged := copyCandidateContext(items[index].Candidates)
	for i := range items {
		if i == index {
			continue
		}
		if !nearbyForLocationReasoning(items[index].Message, items[i].Message) {
			continue
		}
		merged.Stops = append(merged.Stops, items[i].Candidates.Stops...)
		merged.Vehicles = append(merged.Vehicles, items[i].Candidates.Vehicles...)
		merged.Areas = append(merged.Areas, items[i].Candidates.Areas...)
		merged.Incidents = append(merged.Incidents, items[i].Candidates.Incidents...)
	}
	merged = dedupeCandidates(merged)
	if len(merged.Stops) > maxStopCandidates+4 {
		merged.Stops = merged.Stops[:maxStopCandidates+4]
	}
	if len(merged.Vehicles) > maxVehicleCandidates+4 {
		merged.Vehicles = merged.Vehicles[:maxVehicleCandidates+4]
	}
	if len(merged.Areas) > maxAreaCandidates+4 {
		merged.Areas = merged.Areas[:maxAreaCandidates+4]
	}
	if len(merged.Incidents) > maxIncidentCandidates+4 {
		merged.Incidents = merged.Incidents[:maxIncidentCandidates+4]
	}
	return merged
}

func copyCandidateContext(candidates CandidateContext) CandidateContext {
	return CandidateContext{
		Stops:     append([]StopCandidate(nil), candidates.Stops...),
		Vehicles:  append([]VehicleCandidate(nil), candidates.Vehicles...),
		Areas:     append([]AreaCandidate(nil), candidates.Areas...),
		Incidents: append([]IncidentCandidate(nil), candidates.Incidents...),
	}
}

func nearbyForLocationReasoning(target, context store.ChatAnalyzerMessage) bool {
	if target.ReplyToMessageID != 0 && target.ReplyToMessageID == context.MessageID {
		return true
	}
	if context.ReplyToMessageID != 0 && context.ReplyToMessageID == target.MessageID {
		return true
	}
	if !target.MessageDate.IsZero() && !context.MessageDate.IsZero() {
		delta := target.MessageDate.Sub(context.MessageDate)
		if delta < 0 {
			delta = -delta
		}
		return delta <= 15*time.Minute
	}
	delta := target.MessageID - context.MessageID
	if delta < 0 {
		delta = -delta
	}
	return delta <= 5
}

func looksLikeTransportSignal(text string) bool {
	clean := normalizeText(text)
	if clean == "" {
		return false
	}
	needles := []string{
		"kontrole", "kontrol", "controller", "inspection", "ticket", "parbaude", "sods",
		"menti", "ment", "policija", "municipal", "rpp", "reid", "raid", "iekap", "iekapa", "izkap", "izkapa", "stav", "brauc",
		"gaid", "sed", "sez", "divi", "dvoe", "dvoje", "2oe", "2e", "two", "waiting", "standing", "sitting",
		"есть", "контрол", "провер", "штраф", "полици",
		"зашли", "зашел", "сели", "сел", "вошли", "вошел", "вышли", "вышел", "едут", "ехали", "стоят", "стоит", "ждут", "сидят",
	}
	for _, needle := range needles {
		if strings.Contains(clean, normalizeText(needle)) {
			return true
		}
	}
	return false
}

func mergeLocationReasoningDecision(initial BatchDecision, reasoned BatchDecision, recheckMessageIDs []int64) BatchDecision {
	recheck := make(map[int64]struct{}, len(recheckMessageIDs))
	for _, id := range recheckMessageIDs {
		recheck[id] = struct{}{}
	}
	reasonedIDs := make(map[int64]struct{})
	reasonedReports := make([]BatchReportDecision, 0, len(reasoned.Reports))
	reasonedVotes := make([]BatchVoteDecision, 0, len(reasoned.Votes))
	reasonedIgnored := make(map[int64]BatchIgnoredDecision)
	for _, report := range reasoned.Reports {
		report.SourceMessageIDs = onlyRecheckSourceIDs(report.SourceMessageIDs, recheck)
		if len(report.SourceMessageIDs) == 0 {
			continue
		}
		report.Reason = locationReasoningReason(report.Reason)
		reasonedReports = append(reasonedReports, report)
		for _, id := range report.SourceMessageIDs {
			reasonedIDs[id] = struct{}{}
		}
	}
	for _, vote := range reasoned.Votes {
		vote.SourceMessageIDs = onlyRecheckSourceIDs(vote.SourceMessageIDs, recheck)
		if len(vote.SourceMessageIDs) == 0 {
			continue
		}
		vote.Reason = locationReasoningReason(vote.Reason)
		reasonedVotes = append(reasonedVotes, vote)
		for _, id := range vote.SourceMessageIDs {
			reasonedIDs[id] = struct{}{}
		}
	}
	for _, item := range reasoned.Ignored {
		if _, ok := recheck[item.MessageID]; !ok {
			continue
		}
		item.Reason = locationReasoningReason(item.Reason)
		reasonedIgnored[item.MessageID] = item
		reasonedIDs[item.MessageID] = struct{}{}
	}
	out := BatchDecision{ModelMeta: initial.ModelMeta}
	for _, report := range initial.Reports {
		if anySourceIDIn(report.SourceMessageIDs, reasonedIDs) {
			continue
		}
		out.Reports = append(out.Reports, report)
	}
	for _, vote := range initial.Votes {
		if anySourceIDIn(vote.SourceMessageIDs, reasonedIDs) {
			continue
		}
		out.Votes = append(out.Votes, vote)
	}
	ignored := make([]BatchIgnoredDecision, 0, len(initial.Ignored)+len(reasoned.Ignored))
	for _, item := range initial.Ignored {
		if _, ok := reasonedIDs[item.MessageID]; ok {
			continue
		}
		if next, ok := reasonedIgnored[item.MessageID]; ok {
			ignored = append(ignored, next)
			delete(reasonedIgnored, item.MessageID)
			continue
		}
		ignored = append(ignored, item)
	}
	for _, item := range reasonedIgnored {
		ignored = append(ignored, item)
	}
	out.Reports = append(out.Reports, reasonedReports...)
	out.Votes = append(out.Votes, reasonedVotes...)
	out.Ignored = ignored
	return out
}

func anySourceIDIn(ids []int64, targets map[int64]struct{}) bool {
	for _, id := range ids {
		if _, ok := targets[id]; ok {
			return true
		}
	}
	return false
}

func onlyRecheckSourceIDs(ids []int64, recheck map[int64]struct{}) []int64 {
	out := make([]int64, 0, len(ids))
	seen := make(map[int64]struct{}, len(ids))
	for _, id := range ids {
		if _, ok := recheck[id]; !ok {
			continue
		}
		if _, ok := seen[id]; ok {
			continue
		}
		seen[id] = struct{}{}
		out = append(out, id)
	}
	return out
}

func locationReasoningReason(reason string) string {
	clean := strings.TrimSpace(reason)
	if clean == "" {
		return "location deduction"
	}
	if strings.Contains(strings.ToLower(clean), "deduc") {
		return clean
	}
	return "location deduction: " + clean
}

func combinedBatchResultJSON(initialRaw, reasoningRaw string) string {
	body, err := json.Marshal(struct {
		Initial           json.RawMessage `json:"initial,omitempty"`
		LocationReasoning json.RawMessage `json:"locationReasoning,omitempty"`
	}{
		Initial:           rawJSONOrString(initialRaw),
		LocationReasoning: rawJSONOrString(reasoningRaw),
	})
	if err != nil {
		return initialRaw
	}
	return string(body)
}

func rawJSONOrString(raw string) json.RawMessage {
	clean := strings.TrimSpace(raw)
	if clean == "" {
		return nil
	}
	if json.Valid([]byte(clean)) {
		return json.RawMessage(clean)
	}
	body, err := json.Marshal(clean)
	if err != nil {
		return nil
	}
	return json.RawMessage(body)
}

func reporterUserID(item store.ChatAnalyzerMessage) (int64, error) {
	if item.SenderID > 0 {
		return item.SenderID, nil
	}
	return 0, fmt.Errorf("telegram user id is required")
}

func batchSourcesAndCandidates(byMessageID map[int64]BatchItem, sourceIDs []int64) ([]BatchItem, CandidateContext, error) {
	if len(sourceIDs) == 0 {
		return nil, CandidateContext{}, fmt.Errorf("sourceMessageIds is required")
	}
	sources := make([]BatchItem, 0, len(sourceIDs))
	seen := make(map[int64]struct{}, len(sourceIDs))
	var candidates CandidateContext
	for _, messageID := range sourceIDs {
		if _, ok := seen[messageID]; ok {
			continue
		}
		item, ok := byMessageID[messageID]
		if !ok {
			return nil, CandidateContext{}, fmt.Errorf("source message %d was not in the batch", messageID)
		}
		seen[messageID] = struct{}{}
		sources = append(sources, item)
		candidates.Stops = append(candidates.Stops, item.Candidates.Stops...)
		candidates.Stops = append(candidates.Stops, item.StopDirectory...)
		candidates.Vehicles = append(candidates.Vehicles, item.Candidates.Vehicles...)
		candidates.Areas = append(candidates.Areas, item.Candidates.Areas...)
		candidates.Incidents = append(candidates.Incidents, item.Candidates.Incidents...)
	}
	return sources, dedupeCandidates(candidates), nil
}

func dedupeCandidates(candidates CandidateContext) CandidateContext {
	stopSeen := make(map[string]struct{}, len(candidates.Stops))
	stops := candidates.Stops[:0]
	for _, item := range candidates.Stops {
		if _, ok := stopSeen[item.ID]; ok {
			continue
		}
		stopSeen[item.ID] = struct{}{}
		stops = append(stops, item)
	}
	vehicleSeen := make(map[string]struct{}, len(candidates.Vehicles))
	vehicles := candidates.Vehicles[:0]
	for _, item := range candidates.Vehicles {
		if _, ok := vehicleSeen[item.ID]; ok {
			continue
		}
		vehicleSeen[item.ID] = struct{}{}
		vehicles = append(vehicles, item)
	}
	areaSeen := make(map[string]struct{}, len(candidates.Areas))
	areas := candidates.Areas[:0]
	for _, item := range candidates.Areas {
		if _, ok := areaSeen[item.ID]; ok {
			continue
		}
		areaSeen[item.ID] = struct{}{}
		areas = append(areas, item)
	}
	incidentSeen := make(map[string]struct{}, len(candidates.Incidents))
	incidents := candidates.Incidents[:0]
	for _, item := range candidates.Incidents {
		if _, ok := incidentSeen[item.ID]; ok {
			continue
		}
		incidentSeen[item.ID] = struct{}{}
		incidents = append(incidents, item)
	}
	return CandidateContext{Stops: stops, Vehicles: vehicles, Areas: areas, Incidents: incidents}
}

func validateActiveIncident(incidentID string, incidents []model.IncidentSummary, action string) (validatedTarget, error) {
	clean := strings.TrimSpace(incidentID)
	for _, incident := range incidents {
		if strings.TrimSpace(incident.ID) == clean {
			cleanAction := strings.ToLower(strings.TrimSpace(action))
			dedupeKey := "vote:" + clean + ":" + cleanAction
			if cleanAction == ActionConfirmation {
				dedupeKey = ongoingVoteDedupeKey(clean)
			}
			return validatedTarget{incidentID: clean, dedupeKey: dedupeKey}, nil
		}
	}
	return validatedTarget{}, fmt.Errorf("incident was not active")
}

func ongoingVoteDedupeKey(incidentID string) string {
	return "vote:" + strings.TrimSpace(incidentID) + ":" + ActionSighting
}

func markSources(outcomes map[int64]batchMessageOutcome, sources []BatchItem, outcome batchMessageOutcome) {
	for _, source := range sources {
		outcomes[source.Message.MessageID] = outcome
	}
}

func batchOutcomeJSON(batchID, kind, note string, payload any) string {
	body, err := json.Marshal(struct {
		BatchID string `json:"batchId"`
		Kind    string `json:"kind"`
		Note    string `json:"note,omitempty"`
		Payload any    `json:"payload,omitempty"`
	}{
		BatchID: batchID,
		Kind:    strings.TrimSpace(kind),
		Note:    strings.TrimSpace(note),
		Payload: payload,
	})
	if err != nil {
		return ""
	}
	return string(body)
}

func analysisJSONWithProcessingAttempt(raw string, attempt int) string {
	if attempt <= 0 {
		return strings.TrimSpace(raw)
	}
	body := make(map[string]any)
	if clean := strings.TrimSpace(raw); clean != "" {
		if err := json.Unmarshal([]byte(clean), &body); err != nil {
			return clean
		}
	}
	if body == nil {
		return strings.TrimSpace(raw)
	}
	body["processingAttempt"] = attempt
	encoded, err := json.Marshal(body)
	if err != nil {
		return strings.TrimSpace(raw)
	}
	return string(encoded)
}

func messageProcessingAttempts(item store.ChatAnalyzerMessage) int64 {
	var marker struct {
		ProcessingAttempt int64 `json:"processingAttempt"`
	}
	if err := json.Unmarshal([]byte(strings.TrimSpace(item.AnalysisJSON)), &marker); err == nil && marker.ProcessingAttempt > 0 {
		return marker.ProcessingAttempt
	}
	attempts := item.Attempts
	if attempts > 1 && strings.HasPrefix(strings.TrimSpace(item.AppliedActionID), chatAnalyzerActionIDPrefix) {
		// Rows created before processingAttempt was persisted count both the
		// durable action claim and its outcome. Treat that pair as one logical
		// attempt so legacy pending work also retains the intended backoff.
		return (attempts + 1) / 2
	}
	return attempts
}

func nextMessageProcessingAttempt(item store.ChatAnalyzerMessage) int64 {
	return messageProcessingAttempts(item) + 1
}

func chatAnalyzerBatchID(now time.Time) string {
	return fmt.Sprintf("chat-batch-%s-%d", now.UTC().Format("20060102T150405Z"), now.UnixNano())
}

func normalizeDecision(decision Decision) (Decision, error) {
	decision.Action = strings.ToLower(strings.TrimSpace(decision.Action))
	decision.TargetType = strings.ToLower(strings.TrimSpace(decision.TargetType))
	decision.TargetID = strings.TrimSpace(decision.TargetID)
	switch decision.Action {
	case ActionSighting, ActionNotice, ActionCleared, ActionConfirmation, ActionDenial, ActionIgnore:
	default:
		return Decision{}, fmt.Errorf("unsupported action %q", decision.Action)
	}
	if decision.Action == ActionIgnore {
		decision.TargetType = TargetNone
		return decision, nil
	}
	switch decision.TargetType {
	case TargetStop, TargetVehicle, TargetArea, TargetIncident:
		if decision.TargetID == "" {
			return Decision{}, fmt.Errorf("missing target id")
		}
	case TargetNone, "":
		return Decision{}, fmt.Errorf("missing target type")
	default:
		return Decision{}, fmt.Errorf("unsupported target type %q", decision.TargetType)
	}
	return decision, nil
}

func validateTarget(decision Decision, candidates CandidateContext) (validatedTarget, error) {
	switch decision.TargetType {
	case TargetStop:
		for _, stop := range candidates.Stops {
			if stop.ID == decision.TargetID {
				incidentID := reports.StopIncidentID(stop.ID)
				if decision.Action == ActionDenial || decision.Action == ActionCleared {
					return validatedTarget{stop: stop, incidentID: incidentID, dedupeKey: "vote:" + incidentID + ":" + decision.Action}, nil
				}
				return validatedTarget{stop: stop, incidentID: incidentID, dedupeKey: "sighting:stop:" + stop.ID}, nil
			}
		}
	case TargetVehicle:
		for _, vehicle := range candidates.Vehicles {
			if vehicle.ID == decision.TargetID {
				scope := vehicle.ID
				if vehicle.PublicVehicleID != "" {
					scope = "public:" + vehicle.PublicVehicleID
				}
				incidentID := reports.VehicleIncidentID(scope)
				if decision.Action == ActionDenial || decision.Action == ActionCleared {
					return validatedTarget{vehicle: vehicle, incidentID: incidentID, dedupeKey: "vote:" + incidentID + ":" + decision.Action}, nil
				}
				return validatedTarget{vehicle: vehicle, incidentID: incidentID, dedupeKey: "sighting:vehicle:" + scope}, nil
			}
		}
	case TargetArea:
		for _, area := range candidates.Areas {
			if area.ID == decision.TargetID {
				area.RadiusMeters = areaRadiusForConfidence(area.RadiusMeters, decision.Confidence)
				scopeKey := reports.AreaScopeKey(model.AreaReportInput{
					Latitude:     area.Latitude,
					Longitude:    area.Longitude,
					RadiusMeters: area.RadiusMeters,
					Description:  areaPublicDescription(area),
				})
				incidentID := reports.AreaIncidentID(scopeKey)
				if decision.Action == ActionDenial || decision.Action == ActionCleared {
					return validatedTarget{area: area, incidentID: incidentID, dedupeKey: "vote:" + incidentID + ":" + decision.Action}, nil
				}
				return validatedTarget{area: area, incidentID: incidentID, dedupeKey: "sighting:area:" + scopeKey}, nil
			}
		}
	case TargetIncident:
		for _, incident := range candidates.Incidents {
			if incident.ID == decision.TargetID {
				return validatedTarget{incidentID: incident.ID, dedupeKey: "vote:" + incident.ID + ":" + decision.Action}, nil
			}
		}
	}
	return validatedTarget{}, fmt.Errorf("target was not in validated candidates")
}

func decisionJSON(decision Decision) string {
	body, err := json.Marshal(decision)
	if err != nil {
		return ""
	}
	return string(body)
}
