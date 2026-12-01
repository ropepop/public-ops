package chatanalyzer

import (
	"fmt"
	"regexp"
	"sort"
	"strings"
	"time"
	"unicode"

	"satiksmebot/internal/model"
	"satiksmebot/internal/reports"
	"satiksmebot/internal/store"
)

func areaPublicDescription(area AreaCandidate) string {
	label := strings.Join(strings.Fields(area.Label), " ")
	if label == "" {
		label = "approximate inspection area"
	}
	runes := []rune(label)
	if len(runes) > 160 {
		label = string(runes[:157]) + "..."
	}
	return label
}

var boardingOrStop = regexp.MustCompile(`\b(?:board(?:ed|ing)?|got on|sel|sela|seli|zasel|zasla|zasli|vosel|vosla|vosli|iekap\w*|stops?|pietur\w*|ostanov\w*)\b`)

func areaOnlyReport(input BatchInput) bool {
	primary := input.Messages[0]
	texts := []string{primary.Text}
	if primary.ReplyToMessageID != 0 {
		found := false
		for _, parent := range messageContext(input) {
			if parent.MessageID == primary.ReplyToMessageID && parent.ChatID == primary.ChatID {
				texts = append(texts, parent.Text)
				found = true
				break
			}
		}
		if !found {
			return false
		}
	}
	for _, text := range texts {
		if normalized := normalizeText(text); boardingOrStop.MatchString(normalized) || len(mentionedModes(normalized)) > 0 || len(statedRoutes(text, input.Catalog)) > 0 {
			return false
		}
	}
	return true
}

// checkedPicks applies the host checks to a readable answer and returns the rows to post, in offered order.
// Rows are grounded by construction: host search reads only PRIMARY and its reply ancestors.
func checkedPicks(input BatchInput, answer Answer, rows []SearchRow) []SearchRow {
	if answer.Kind == "none" || !answer.Now {
		return nil
	}
	picked := make(map[int]bool)
	for _, number := range answer.Pick {
		if number < 1 || number > len(rows) || rows[number-1].Number != number || picked[number] {
			return nil // a readable pick outside the offer posts nothing and is not retried
		}
		picked[number] = true
	}
	queries, conflicting := hostQueries(input), make(map[int]bool)
	for i, row := range rows {
		if !picked[row.Number] {
			continue
		}
		for _, other := range rows[:i] {
			if picked[other.Number] && normalizeText(row.Name) != normalizeText(other.Name) && sharedNamedPhrase(row, other, queries) {
				conflicting[row.Number], conflicting[other.Number] = true, true
			}
		}
	}
	// A shared name cannot decide between different subjects; do not guess which one the source meant.
	for number := range conflicting {
		delete(picked, number)
	}
	// Reply evidence stays intact; only explicit one-word headings and origins in PRIMARY are excluded.
	locationQueries := append([]string(nil), queries...)
	locationQueries[0] = explicitOrigin.ReplaceAllString(explicitHeading.ReplaceAllString(normalizeText(locationQueries[0]), " "), " ")
	matchedPlaces, originalPlaces := make(map[string]bool), make(map[string]bool)
	matches := SearchLocations(input, locationQueries)
	for _, row := range matches {
		matchedPlaces[normalizeText(row.Name)] = true
		if !row.added {
			originalPlaces[normalizeText(row.Name)] = true
		}
	}
	nonHeadingQueries := append([]string(nil), queries...)
	nonHeadingQueries[0] = headingOrDestination.ReplaceAllString(normalizeText(queries[0]), " ")
	scorer := newNameScorer(input)
	pickedPlaces := make(map[string]int)
	groups, platforms := make(map[string]SearchRow), make(map[string][]SearchRow)
	for _, row := range rows {
		if row.Group != "" && row.ID == row.Group {
			groups[row.Group] = row
		} else if row.Group != "" {
			platforms[row.Group] = append(platforms[row.Group], row)
		}
	}
	primary := input.Messages[0].Text
	routeStated := len(statedRoutes(primary, input.Catalog)) > 0
	stated := routeStated || len(mentionedModes(normalizeText(primary))) > 0
	// Supplemental alternatives supported only by the same fragment add no independent place evidence.
	sameFragment := func(row SearchRow) bool {
		if !row.added || !matchedPlaces[normalizeText(row.Name)] || row.Quality == "partial" && !routeStated {
			return false
		}
		scorer.expanded = true
		for _, other := range matches {
			if normalizeText(other.Name) == normalizeText(row.Name) {
				continue
			}
			if !other.added || other.Quality != "partial" {
				return false
			}
			for _, query := range locationQueries {
				for _, word := range strings.Fields(normalizeText(query)) {
					otherScore, _ := scorer.score(word, other.Name, rowNames(other)[1:])
					selectedScore, _ := scorer.score(word, row.Name, rowNames(row)[1:])
					if otherScore > 0 && selectedScore == 0 {
						return false
					}
				}
			}
		}
		return true
	}
	for _, row := range rows {
		places := matchedPlaces
		if !row.added {
			places = originalPlaces
		}
		if picked[row.Number] && row.Quality != "exact" && row.Quality != "stem" && (len(places) != 1 || !places[normalizeText(row.Name)]) && !sameFragment(row) {
			delete(picked, row.Number)
		}
		if picked[row.Number] {
			scorer.expanded = row.added
			aliases := rowNames(row)[1:]
			primaryMatch, _ := scorer.score(normalizeText(queries[0]), row.Name, aliases)
			supported := false
			for _, query := range nonHeadingQueries {
				match, _ := scorer.score(normalizeText(query), row.Name, aliases)
				supported = supported || match > 0
			}
			if primaryMatch > 0 && !supported {
				delete(picked, row.Number) // a heading alone cannot establish the inspectors' location
			}
		}
		if picked[row.Number] {
			pickedPlaces[normalizeText(row.Name)]++
		}
	}
	// A platform stands only when the message singles it out among its offered siblings: the stated route or mode
	// left only this platform, or only its next stop or destination is named. Otherwise the target is the stop group.
	singledOut := func(row SearchRow) bool {
		siblings := platforms[row.Group]
		if stated && len(siblings) == 1 {
			return true
		}
		var heading []string
		for _, sibling := range siblings {
			if sibling.headsToward(queries) {
				heading = append(heading, sibling.ID)
			}
		}
		return len(heading) == 1 && heading[0] == row.ID
	}
	areaOnly := answer.Kind == "present" && areaOnlyReport(input)
	var out []SearchRow
	done := make(map[string]bool)
	for _, row := range rows {
		place := normalizeText(row.Name)
		if !picked[row.Number] || done[place] {
			continue
		}
		if group, ok := groups[row.Group]; ok && row.ID != row.Group && (pickedPlaces[place] > 1 || !singledOut(row)) {
			row = group
		}
		if areaOnly && row.incidentID == "" && row.Blocked == "" && (row.stop != nil || row.area != nil && row.area.Kind == "stop_group") {
			for _, district := range rows {
				if district.Blocked == "" && district.area != nil && district.area.Kind == "district" && normalizeText(district.Name) == place {
					row = district
					break
				}
			}
		}
		done[place] = true
		out = append(out, row)
	}
	if answer.Kind == "present" && len(out) > 1 {
		newFixedReport := func(row SearchRow) bool {
			return row.Blocked == "" && row.incidentID == "" && (row.stop != nil || row.area != nil)
		}
		texts := []string{primary}
		for _, parent := range messageContext(input) {
			if parent.MessageID == input.Messages[0].ReplyToMessageID {
				texts = append(texts, parent.Text)
				break
			}
		}
		best, bestScore, bestOrder := -1, -1, len(answer.Pick)
		for i, row := range out {
			if !newFixedReport(row) {
				continue
			}
			scorer.expanded = row.added
			score, aliases := 0, rowNames(row)[1:]
			for _, text := range texts {
				match, _ := scorer.score(normalizeText(text), row.Name, aliases)
				score = max(score, match)
			}
			order := len(answer.Pick)
			for j, number := range answer.Pick {
				if normalizeText(rows[number-1].Name) == normalizeText(row.Name) {
					order = j // platform/group/district replacement preserves the selected name
					break
				}
			}
			if score > bestScore || score == bestScore && order < bestOrder {
				best, bestScore, bestOrder = i, score, order
			}
		}
		kept := out[:0]
		for i, row := range out {
			if !newFixedReport(row) || i == best {
				kept = append(kept, row)
			}
		}
		out = kept
	}
	return out
}

func rowNames(row SearchRow) []string {
	out := append([]string{row.Name}, stopLocationAliases(row.Name)...)
	for _, place := range reviewedLocations.Places {
		if place.ID == row.ID {
			out = append(out, place.Aliases...)
		}
	}
	return out
}

func sharedNamedPhrase(a, b SearchRow, queries []string) bool {
	for _, left := range rowNames(a) {
		phrase := nameStems(normalizeText(left))
		for _, right := range rowNames(b) {
			if phrase != nameStems(normalizeText(right)) {
				continue
			}
			for _, query := range queries {
				if phraseMatch(nameStems(normalizeText(query)), phrase) {
					return true
				}
			}
		}
	}
	return false
}

func (row SearchRow) headsToward(queries []string) bool {
	for _, name := range row.directions {
		if normalized := normalizeText(name); len([]rune(normalized)) >= 3 && normalized != normalizeText(row.Name) {
			for _, query := range queries {
				for _, cue := range []string{"toward", "uz", "virziena", "v storonu", "v napravlenii"} {
					if phraseMatch(nameStems(normalizeText(query)), nameStems(cue+" "+normalized)) {
						return true
					}
				}
			}
		}
	}
	return false
}

// finishAnswer freezes only checked, postable rows. Confidence is a legacy wire policy, not a probability.
func finishAnswer(input BatchInput, answer Answer, rows []SearchRow) (Plan, error) {
	if len(input.Messages) != 1 {
		return Plan{}, fmt.Errorf("analysis requires one primary")
	}
	if answer.Kind != "present" && answer.Kind != "clear" && answer.Kind != "none" {
		return Plan{}, fmt.Errorf("invalid answer kind")
	}
	message := input.Messages[0]
	routes := make([]string, 0)
	for route := range statedRoutes(message.Text, input.Catalog) {
		routes = append(routes, route)
	}
	sort.Strings(routes)
	mode := "unknown"
	modes := mentionedModes(normalizeText(message.Text))
	if len(modes) == 1 {
		for stated := range modes {
			mode = stated
		}
		if mode == "trol" {
			mode = "trolleybus"
		}
	}
	plan := Plan{Actions: []store.ChatAnalyzerAction{}, Decision: BatchDecision{Reports: []BatchReportDecision{}, Votes: []BatchVoteDecision{}, Ignored: []BatchIgnoredDecision{}}, Sources: []store.ChatAnalyzerSourcePlan{{ID: message.ID, Attempt: message.Attempts}}}
	targets := checkedPicks(input, answer, rows)
	if len(targets) > 0 && message.SenderID <= 0 {
		plan.Sources[0].LastError = "source_reporter_invalid"
	}
	if message.SenderID > 0 {
		// Ordinals follow offered row order so a reordered pick list cannot change action identities.
		for _, row := range targets {
			ordinal := len(plan.Actions) + 1
			if row.Blocked != "" {
				continue
			}
			request, targetKey, err := requestForRow(row, answer.Kind, message)
			if err != nil {
				return Plan{}, err
			}
			if request == nil {
				continue
			}
			action := store.ChatAnalyzerAction{ID: chatAnalyzerActionID(message.ID, ordinal), PrimaryMessageID: message.ID, SignalIndex: ordinal, SourceMessageIDs: []string{message.ID}, State: "ready", Request: request, TargetKey: targetKey, ObservedAt: message.MessageDate}
			plan.Actions = append(plan.Actions, action)
			interpretation := BatchReportDecision{PrimaryMessageID: message.MessageID, SignalIndex: ordinal, Action: request.Action, TargetType: request.TargetType, TargetID: row.ID, SourceMessageIDs: []int64{message.MessageID}, TransportMode: mode, StatedRouteLabels: routes, Language: messageLanguage(message.Text), TimeIntent: "current", LocationOutcome: "exact"}
			if row.area != nil {
				interpretation.LocationOutcome = "approximate"
			}
			if row.Kind == TargetIncident {
				for _, incident := range input.Incidents {
					if incident.ID == row.ID && incident.Scope == TargetArea {
						interpretation.LocationOutcome = "approximate"
					}
				}
			}
			if request.TargetType == TargetIncident {
				interpretation.TargetID = request.IncidentID
				plan.Decision.Votes = append(plan.Decision.Votes, interpretation)
			} else {
				plan.Decision.Reports = append(plan.Decision.Reports, interpretation)
			}
		}
	}
	if len(plan.Actions) == 0 {
		timeIntent := "current"
		if answer.Kind == "none" {
			timeIntent = "unknown"
		} else if !answer.Now {
			timeIntent = "non_current"
		}
		intent := map[string]string{"present": ActionSighting, "clear": ActionCleared, "none": ActionIgnore}[answer.Kind]
		plan.Decision.Ignored = append(plan.Decision.Ignored, BatchIgnoredDecision{MessageID: message.MessageID, SignalIndex: 1, Intent: intent, TimeIntent: timeIntent, LocationOutcome: "unresolved", TransportMode: mode, StatedRouteLabels: routes})
	}
	plan.Sources[0].AnalysisJSON = mustJSON(plan.Decision)
	return plan, nil
}

func requestForRow(row SearchRow, kind string, message store.ChatAnalyzerMessage) (*store.ChatAnalyzerActionRequest, string, error) {
	if row.Blocked != "" {
		return nil, "", nil
	}
	request := &store.ChatAnalyzerActionRequest{Action: ActionSighting, TargetType: row.Kind, Confidence: 1, IncidentID: row.incidentID}
	if row.incidentID != "" {
		request.TargetType = TargetIncident
		request.Action = ActionConfirmation
		if kind == "clear" {
			request.Action = ActionCleared
		}
		key := "vote:" + row.incidentID + ":" + request.Action
		if request.Action == ActionConfirmation {
			key = ongoingVoteDedupeKey(row.incidentID)
		}
		return request, key, nil
	}
	if kind == "clear" {
		return nil, "", nil
	}
	switch {
	case row.stop != nil:
		request.StopID = row.stop.ID
		request.IncidentID = reports.StopIncidentID(row.stop.ID)
		return request, "sighting:stop:" + row.stop.ID, nil
	case row.vehicle != nil:
		v := row.vehicle
		request.VehicleSnapshotAt = v.SnapshotAt.UTC().Format(time.RFC3339Nano)
		request.Vehicle = &model.VehicleReportInput{PublicVehicleID: v.PublicVehicleID, StopID: v.StopID, Mode: v.Mode, RouteLabel: v.RouteLabel, Direction: v.Direction, Destination: v.Destination, DepartureSeconds: v.DepartureSeconds, LiveRowID: v.LiveRowID}
		if v.PublicVehicleID != "" && !v.SnapshotAt.IsZero() && v.SnapshotAt.Truncate(time.Second).Equal(message.MessageDate.Truncate(time.Second)) {
			request.Vehicle.Latitude, request.Vehicle.Longitude = &v.Latitude, &v.Longitude
		}
		scope := v.ID
		if v.PublicVehicleID != "" {
			scope = "public:" + v.PublicVehicleID
		}
		request.IncidentID = reports.VehicleIncidentID(scope)
		return request, "sighting:vehicle:" + scope, nil
	case row.area != nil:
		area, err := normalizeCandidateArea(*row.area)
		if err != nil {
			return nil, "", err
		}
		request.Area = &model.AreaReportInput{Latitude: area.Latitude, Longitude: area.Longitude, RadiusMeters: area.RadiusMeters, Description: areaPublicDescription(area)}
		scope := reports.AreaScopeKey(*request.Area)
		request.IncidentID = reports.AreaIncidentID(scope)
		return request, "sighting:area:" + scope, nil
	}
	return nil, "", fmt.Errorf("offered row has no grounded target")
}

func messageLanguage(text string) string {
	for _, r := range text {
		if unicode.In(r, unicode.Cyrillic) {
			return "ru"
		}
	}
	return "und"
}

func ongoingVoteDedupeKey(incidentID string) string {
	return "vote:" + strings.TrimSpace(incidentID) + ":" + ActionSighting
}
func chatAnalyzerBatchID(now time.Time) string {
	return fmt.Sprintf("chat-batch-%s-%d", now.UTC().Format("20060102T150405Z"), now.UnixNano())
}

func replyAncestor(primary store.ChatAnalyzerMessage, sourceID int64, byID map[int64]BatchItem) bool {
	current := primary
	seen := map[int64]bool{primary.MessageID: true}
	for depth := 0; depth < 3; depth++ {
		parent, ok := byID[current.ReplyToMessageID]
		if !ok || seen[parent.Message.MessageID] || parent.Message.ChatID != primary.ChatID || parent.Message.MessageDate.IsZero() || parent.Message.MessageDate.After(current.MessageDate) {
			return false
		}
		current = parent.Message
		seen[current.MessageID] = true
		if current.MessageID == sourceID {
			return true
		}
	}
	return false
}

// AgentPlan converts a validated agent stop selection into the research plan format.
func AgentPlan(input BatchInput, kind string, now bool, placeID string) (Plan, error) {
	answer := Answer{Kind: kind, Now: now}
	var rows []SearchRow
	if placeID != "" && input.Catalog != nil {
		for _, stop := range input.Catalog.Stops {
			if stop.ID == placeID {
				candidate := StopCandidate{ID: stop.ID, Name: stop.Name}
				rows = []SearchRow{{Number: 1, ID: stop.ID, Name: stop.Name, Kind: TargetStop, Quality: "exact", stop: &candidate}}
				answer.Pick = []int{1}
				break
			}
		}
		if len(rows) == 0 {
			return Plan{}, fmt.Errorf("unknown agent place")
		}
	}
	return finishAnswer(input, answer, rows)
}

// AgentPlanRow converts a previously returned search result into a plan.
func AgentPlanRow(input BatchInput, kind string, now bool, row SearchRow) (Plan, error) {
	if row.Blocked != "" {
		return Plan{}, fmt.Errorf("blocked agent place")
	}
	row.Number = 1
	return finishAnswer(input, Answer{Kind: kind, Now: now, Pick: []int{1}}, []SearchRow{row})
}

// AgentContext applies the same context and reply boundaries as the analyzer prompt.
func AgentContext(input BatchInput) (primary string, context, ancestors []string, err error) {
	if len(input.Messages) != 1 {
		return "", nil, nil, fmt.Errorf("analysis requires one primary")
	}
	primary = input.Messages[0].Text
	earlier := messageContext(input)
	byID := make(map[int64]BatchItem, len(earlier))
	for _, message := range earlier {
		byID[message.MessageID] = BatchItem{Message: message}
	}
	for _, message := range earlier {
		context = append(context, message.Text)
		if replyAncestor(input.Messages[0], message.MessageID, byID) {
			ancestors = append(ancestors, message.Text)
		}
	}
	return
}
