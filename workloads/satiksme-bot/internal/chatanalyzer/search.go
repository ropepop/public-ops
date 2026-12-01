package chatanalyzer

import (
	"fmt"
	"math"
	"regexp"
	"slices"
	"sort"
	"strconv"
	"strings"

	"satiksmebot/internal/model"
)

var nonServiceNumber = regexp.MustCompile(`\b\d{1,2}\s*[:.]\s*\d{2}\b|\b\d{1,2}\s*[/.-]\s*\d{1,2}(?:\s*[/.-]\s*\d{2,4})?\b`)
var serviceNumber = regexp.MustCompile(`^([0-9]{1,3})(?:[aiyeomuntyj]{0,3})$`)
var attachedService = regexp.MustCompile(`^([0-9]{1,3})([^0-9]+)$`)
var transportObservation = regexp.MustCompile(`^(?:board|sel|zas|vis|vish|vys|iekap|izkap|edut|edet|edu|brauc|stav|sto|stoy|joprojam|ese|esce|esh)`)

var explicitHeading = regexp.MustCompile(`\b(?:toward|uz|virziena|v storonu|v napravlenii)\s+\S+`)
var explicitOrigin = regexp.MustCompile(`\b(?:from|iz|ot|no)\s+\S+`)
var headingOrDestination = regexp.MustCompile(`\b(?:(?:toward|uz|virziena|v storonu|v napravlenii|do)\s+\S+|\S+\s+virziena)\b`)
var stopStatement = regexp.MustCompile(`\b(?:boarded|at|pie|na|seli|zasli|zasel|iekap\w*|pietur\w*|ostanov\w*)\b`)

type SearchRow struct {
	Number     int    `json:"number"`
	ID         string `json:"id"`
	Kind       string `json:"kind"`
	Name       string `json:"name"`
	Note       string `json:"note"`
	Blocked    string `json:"blocked,omitempty"`
	Quality    string `json:"quality"`
	Group      string `json:"group,omitempty"`
	added      bool   // supplemental matches cannot veto a previously eligible pick
	score      int
	stop       *StopCandidate
	vehicle    *VehicleCandidate
	area       *AreaCandidate
	incidentID string
	directions []string // a platform's next stops and destinations, for the host platform check
}

// AgentRadius returns the radius used by the host publish limit.
func (r SearchRow) AgentRadius() float64 {
	if r.area != nil {
		return float64(r.area.RadiusMeters)
	}
	return 0
}

// SearchLocations is the single lookup path for stop groups, places, vehicles and open reports.
func SearchLocations(input BatchInput, queries []string) []SearchRow {
	scorer := newNameScorer(input)
	offered := searchLocations(input, queries, scorer)
	if len(offered) == 8 {
		return offered
	}
	// New weak matches fill spare slots; preserve every original row and its number.
	seen := make(map[string]bool)
	for _, row := range offered {
		seen[row.Kind+":"+row.ID] = true
	}
	scorer.expanded = true
	for _, row := range searchLocations(input, queries, scorer) {
		if seen[row.Kind+":"+row.ID] || row.Group != "" && row.ID != row.Group {
			continue
		}
		row.added = true
		row.Number = len(offered) + 1
		offered = append(offered, row)
		seen[row.Kind+":"+row.ID] = true
		if len(offered) == 8 {
			break
		}
	}
	return offered
}

func searchLocations(input BatchInput, queries []string, scorer nameScorer) []SearchRow {
	found := make(map[string]SearchRow)
	names := model.StopNameLookup(input.Catalog)
	for _, query := range queries {
		rows := searchPhrase(input, query, scorer, names)
		for _, row := range rows {
			key := row.Kind + ":" + row.ID
			if old, ok := found[key]; !ok || row.score > old.score {
				found[key] = row
			}
		}
	}
	rows := make([]SearchRow, 0, len(found))
	for _, row := range found {
		rows = append(rows, row)
	}
	sort.Slice(rows, func(i, j int) bool {
		a, b := rows[i], rows[j]
		if a.score != b.score {
			return a.score > b.score
		}
		if x, y := normalizeText(a.Name), normalizeText(b.Name); x != y {
			return x < y
		}
		if a.Note != b.Note {
			return a.Note < b.Note
		}
		if a.Kind != b.Kind {
			return a.Kind < b.Kind
		}
		return a.ID < b.ID
	})
	platforms := make(map[string][]SearchRow)
	offered := rows[:0]
	for _, row := range rows {
		if row.Group != "" && row.ID != row.Group {
			platforms[row.Group] = append(platforms[row.Group], row)
		} else {
			offered = append(offered, row)
		}
	}
	offered = offered[:min(len(offered), 8)]
	for _, row := range offered {
		if group := platforms[row.ID]; len(offered)+len(group) <= 8 {
			offered = append(offered, group...)
		}
	}
	for i := range offered {
		offered[i].Number = i + 1
	}
	return offered
}

func searchPhrase(input BatchInput, text string, scorer nameScorer, names map[string]string) []SearchRow {
	needle := normalizeText(text)
	if needle == "" {
		return nil
	}

	var sourceText string
	if len(input.Messages) == 1 {
		sourceText = input.Messages[0].Text
	}
	routes, modes := statedRoutes(sourceText, input.Catalog), mentionedModes(normalizeText(sourceText))
	shortRoutes := routes
	if !stopStatement.MatchString(normalizeText(sourceText)) {
		shortRoutes = nil
	}
	stops := candidateStops(input.Catalog, text, scorer, shortRoutes)
	groups := make(map[string][]StopCandidate)
	for _, stop := range stops {
		groups[stopNameKey(stop.Name)] = append(groups[stopNameKey(stop.Name)], stop)
	}
	var rows []SearchRow
	for key, group := range groups {
		remaining := group
		if len(routes) != 0 || len(modes) != 0 {
			remaining = nil
			for _, stop := range group {
				routeOK, modeOK := len(routes) == 0, len(modes) == 0
				for route := range routes {
					routeOK = routeOK || stopHasRoute(stop, route)
				}
				for mode := range modes {
					modeOK = modeOK || stopHasMode(stop, mode)
				}
				if routeOK && modeOK {
					remaining = append(remaining, stop)
				}
			}
		}
		// A contradicted filter cannot turn a complete group into an unrelated platform.
		if len(remaining) == 0 {
			continue
		}
		row := SearchRow{ID: "name:" + strings.ReplaceAll(key, " ", "-"), Kind: TargetArea, Name: group[0].Name, score: group[0].Score, Quality: group[0].Quality}
		if len(group) > 1 {
			area := stopGroupArea(group)
			row.area = &area
			row.Group = row.ID
			row.Note = fmt.Sprintf("GROUP; %d platforms; area %dm", len(group), area.RadiusMeters)
			rows = append(rows, checkedAreaRow(row))
			if row.Quality == "partial" {
				continue
			}
		}
		for _, stop := range remaining {
			platform := row
			platform.ID = stop.ID
			platform.Kind = TargetStop
			platform.area = nil
			platform.stop = &stop
			platform.Note, platform.directions = platformNote(input.Catalog, stop, names)
			if !hasCoordinates(stop.Latitude, stop.Longitude) {
				platform.Blocked = "missing or invalid coordinates"
				platform.Note += "; BLOCKED: " + platform.Blocked
			}
			rows = append(rows, platform)
		}
	}
	for _, place := range reviewedLocations.Places {
		score, quality := scorer.score(needle, place.Name, place.Aliases)
		if score == 0 {
			continue
		}
		area := AreaCandidate{ID: place.ID, Label: place.Name, Latitude: place.Latitude, Longitude: place.Longitude, RadiusMeters: place.RadiusMeters, Anchors: []string{place.Name}, AnchorIDs: place.AnchorIDs, Relations: place.Relations, Kind: place.Kind}
		row := SearchRow{ID: place.ID, Kind: TargetArea, Name: place.Name, Note: fmt.Sprintf("%s; area %dm", place.Kind, place.RadiusMeters), score: score, Quality: quality, area: &area}
		rows = append(rows, checkedAreaRow(row))
	}
	for _, vehicle := range candidateVehicles(input.Catalog, input.Vehicles, text, stops, scorer) {
		v := vehicle
		rows = append(rows, SearchRow{ID: v.ID, Kind: TargetVehicle, Name: strings.TrimSpace(v.RouteLabel + " " + v.Mode), Note: strings.TrimSpace(v.Destination + "; " + v.StopName), score: v.Score, Quality: "exact", vehicle: &v})
	}
	// Attach current reports to their real subjects; a name match alone never links two subjects.
	for i := range rows {
		for _, incident := range input.Incidents {
			if !incident.Resolved && sameSubject(rows[i], incident) {
				rows[i].incidentID = incident.ID
				rows[i].Note += "; open report"
				break
			}
		}
	}
	for _, incident := range input.Incidents {
		if incident.Resolved {
			continue
		}
		score, quality := scorer.score(needle, incident.SubjectName, nil)
		if score == 0 {
			continue
		}
		attached := false
		for _, row := range rows {
			attached = attached || row.incidentID == incident.ID
		}
		if !attached {
			rows = append(rows, SearchRow{ID: incident.ID, Kind: TargetIncident, Name: incident.SubjectName, Note: "open report", score: score, Quality: quality, incidentID: incident.ID})
		}
	}
	return rows
}

// platformNote describes a platform's routes and returns the next stops and destinations of all of them, shown or not.
func platformNote(catalog *model.Catalog, stop StopCandidate, names map[string]string) (string, []string) {
	note := strings.Join(append(append([]string{}, stop.Modes...), stop.RouteLabels...), " ")
	actual, ok := model.FindStopByAnyID(catalog, stop.ID)
	if !ok {
		return note, nil
	}
	var paths, directions []string
	for _, route := range catalog.Routes {
		for i, id := range route.StopIDs {
			if id == "" || id != actual.ID && id != actual.LiveID {
				continue
			}
			path := strings.TrimSpace(route.Mode + " " + route.Label)
			if i+1 < len(route.StopIDs) && names[route.StopIDs[i+1]] != "" {
				path += " next " + names[route.StopIDs[i+1]]
				directions = append(directions, names[route.StopIDs[i+1]])
			}
			if first, last := names[route.StopIDs[0]], names[route.StopIDs[len(route.StopIDs)-1]]; first != "" && last != "" {
				path += " (" + first + " - " + last + ")"
				directions = append(directions, last)
			}
			if !slices.Contains(paths, path) {
				paths = append(paths, path)
			}
		}
	}
	sort.Strings(paths)
	if len(paths) > 3 {
		paths = append(paths[:3], fmt.Sprintf("+%d routes", len(paths)-3))
	}
	if len(paths) > 0 {
		note += "; " + strings.Join(paths, "; ")
	}
	return strings.TrimSpace(note), directions
}

func stopGroupArea(group []StopCandidate) AreaCandidate {
	area := AreaCandidate{ID: "name:" + strings.ReplaceAll(stopNameKey(group[0].Name), " ", "-"), Label: group[0].Name, Anchors: []string{group[0].Name}, Kind: "stop_group", Relations: []string{"at", "within"}}
	for _, stop := range group {
		if !hasCoordinates(stop.Latitude, stop.Longitude) {
			return area
		}
		area.Latitude += stop.Latitude
		area.Longitude += stop.Longitude
		area.AnchorIDs = append(area.AnchorIDs, stop.ID)
	}
	area.Latitude /= float64(len(group))
	area.Longitude /= float64(len(group))
	extent := 0.0
	for _, stop := range group {
		extent = math.Max(extent, distanceMetersExact(area.Latitude, area.Longitude, stop.Latitude, stop.Longitude))
	}
	area.RadiusMeters = max(1, int(math.Ceil(extent)))
	return area
}

func checkedAreaRow(row SearchRow) SearchRow {
	normalized, err := normalizeCandidateArea(*row.area)
	if err != nil {
		row.Blocked = "unsupported full extent (maximum 2km)"
		row.Note += "; BLOCKED: " + row.Blocked
	} else {
		row.area = &normalized
	}
	return row
}

func sameSubject(row SearchRow, incident model.IncidentSummary) bool {
	switch {
	case row.stop != nil:
		return incident.Scope == TargetStop && (incident.StopID == row.stop.ID || incident.SubjectID == row.stop.ID)
	case row.vehicle != nil && incident.Vehicle != nil:
		return incident.Scope == TargetVehicle && row.vehicle.PublicVehicleID != "" && incident.Vehicle.PublicVehicleID == row.vehicle.PublicVehicleID
	case row.area != nil && incident.Area != nil:
		return incident.Scope == TargetArea && row.area.Latitude == incident.Area.Latitude && row.area.Longitude == incident.Area.Longitude && row.area.RadiusMeters == incident.Area.RadiusMeters
	}
	return false
}

func statedRoutes(text string, catalog *model.Catalog) map[string]struct{} {
	words := strings.Fields(normalizeText(nonServiceNumber.ReplaceAllString(text, " numberboundary ")))
	for i, word := range words {
		if i+1 < len(words) && slices.Contains([]string{"iela", "ielas", "ulica", "ulice", "dom", "doma", "adrese", "adres"}, word) {
			if _, err := strconv.Atoi(words[i+1]); err == nil {
				words[i+1] = "numberboundary"
			}
		}
	}
	original := append([]string(nil), words...)
	stems := strings.Fields(nameStems(strings.Join(words, " ")))
	maskPlace := func(name string) {
		phrase := strings.Fields(nameStems(normalizeText(name)))
		if len(phrase) == 0 {
			return
		}
		for i := 0; i+len(phrase) <= len(stems); i++ {
			if slices.Equal(stems[i:i+len(phrase)], phrase) {
				// Keep token positions so removing a place cannot join a number to a mode.
				clear(words[i : i+len(phrase)])
			}
		}
	}
	if catalog != nil {
		for _, stop := range catalog.Stops {
			maskPlace(stop.Name)
			for _, alias := range stopLocationAliases(stop.Name) {
				maskPlace(alias)
			}
		}
	}
	for _, place := range reviewedLocations.Places {
		maskPlace(place.Name)
		for _, alias := range place.Aliases {
			maskPlace(alias)
		}
	}
	routes := make(map[string]struct{})
	real := make(map[string]bool)
	if catalog != nil {
		for _, route := range catalog.Routes {
			real[normalizeRouteLabel(route.Label)] = true
		}
		for _, stop := range catalog.Stops {
			for _, label := range stop.RouteLabels {
				real[normalizeRouteLabel(label)] = true
			}
		}
	}
	literal := func(word string) string {
		if real[normalizeRouteLabel(word)] {
			return normalizeRouteLabel(word)
		}
		if match := serviceNumber.FindStringSubmatch(word); match != nil && real[match[1]] {
			return match[1]
		}
		if label, ok := routeWordLabel(word); ok && real[label] {
			return label
		}
		for i, roots := range []string{"perv|pirma|edinic", "vtor|otra|dvoik|dvojk", "tret|tres|troik|trojk", "cetvert|ceturt|cetverk|chetverk", "pat|pjat|piekt|paterk|pjaterk", "sest|shest|sesterk|shesterk", "sedm|sem|septit|semerk", "vosm|astot|vosmerk", "devat|devyat|devit|devatk|devyatk", "desat|desyat|desmit"} {
			for _, root := range strings.Split(roots, "|") {
				if strings.HasPrefix(word, root) && real[strconv.Itoa(i+1)] {
					return strconv.Itoa(i + 1)
				}
			}
		}
		return ""
	}
	mode := func(word string) bool {
		return strings.Contains(word, "marsrut") || word == "route" || len(mentionedModes(word)) > 0
	}
	count := func(i int) bool {
		if i+1 >= len(words) {
			return false
		}
		for _, prefix := range []string{"kontrol", "kontr", "inspekt", "inspect", "cilvek", "celovek", "minut", "sekund", "second", "people", "person", "ticket", "bilet", "zaik", "zak"} {
			if strings.HasPrefix(words[i+1], prefix) {
				return true
			}
		}
		return false
	}
	chain := func(i, step int) {
		for i >= 0 && i < len(words) {
			if slices.Contains([]string{"i", "un", "a", "ili", "and", "or"}, words[i]) {
				i += step
				continue
			}
			label := literal(words[i])
			if label == "" || count(i) {
				break
			}
			routes[label] = struct{}{}
			i += step
		}
	}
	for i, word := range words {
		if match := attachedService.FindStringSubmatch(word); match != nil && mode(match[2]) && real[match[1]] {
			routes[match[1]] = struct{}{}
			chain(i-1, -1)
			continue
		}
		if mode(word) {
			chain(i-1, -1)
			chain(i+1, 1)
			continue
		}
		if !slices.Contains([]string{"na", "v", "uz"}, word) || i+1 >= len(words) || count(i+1) {
			continue
		}
		label := literal(words[i+1])
		if label == "" {
			continue
		}
		for j := max(0, i-4); j < min(len(words), i+9); j++ {
			if transportObservation.MatchString(original[j]) || mode(original[j]) {
				routes[label] = struct{}{}
				chain(i+2, 1)
				break
			}
		}
	}
	return routes
}
