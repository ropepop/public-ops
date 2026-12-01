package chatanalyzer

import (
	_ "embed"
	"encoding/json"
	"sort"
	"strings"
	"unicode"

	"satiksmebot/internal/model"
	"satiksmebot/internal/reports"
)

//go:embed locations.json
var reviewedLocationJSON []byte

type reviewedStopAliases struct {
	ID            string   `json:"id"`
	CanonicalName string   `json:"canonicalName"`
	Aliases       []string `json:"aliases"`
}
type reviewedPlace struct {
	ID           string   `json:"id"`
	Name         string   `json:"name"`
	Aliases      []string `json:"aliases"`
	Kind         string   `json:"kind"`
	Latitude     float64  `json:"latitude"`
	Longitude    float64  `json:"longitude"`
	RadiusMeters int      `json:"radiusMeters"`
	Relations    []string `json:"relations"`
	AnchorIDs    []string `json:"anchorIds"`
}
type reviewedLocationCatalog struct {
	StopAliasGroups []reviewedStopAliases `json:"stopAliasGroups"`
	Places          []reviewedPlace       `json:"places"`
}

var reviewedLocations = func() reviewedLocationCatalog {
	var catalog reviewedLocationCatalog
	if err := json.Unmarshal(reviewedLocationJSON, &catalog); err != nil {
		panic(err)
	}
	return catalog
}()

func phraseMatch(text, phrase string) bool {
	return phrase != "" && strings.Contains(" "+text+" ", " "+phrase+" ")
}

func stopLocationAliases(name string) []string {
	for _, entry := range reviewedLocations.StopAliasGroups {
		if stopNameKey(entry.CanonicalName) == stopNameKey(name) {
			return entry.Aliases
		}
	}
	return nil
}

// Count distinct canonical names; aliases and repeated platforms cannot make a word generic.
type nameScorer struct {
	frequency  map[string]int
	expanded   bool
	names      map[string]bool
	shortNames map[string]map[string]bool
}

func newNameScorer(input BatchInput) nameScorer {
	names := make(map[string]bool)
	if input.Catalog != nil {
		for _, stop := range input.Catalog.Stops {
			names[normalizeText(stop.Name)] = true
		}
	}
	for _, place := range reviewedLocations.Places {
		names[normalizeText(place.Name)] = true
	}
	for _, incident := range input.Incidents {
		names[normalizeText(incident.SubjectName)] = true
	}
	scorer := nameScorer{frequency: make(map[string]int), names: names, shortNames: make(map[string]map[string]bool)}
	for name := range names {
		seen := make(map[string]bool)
		for _, word := range strings.Fields(name) {
			seen[nameStem(word)] = true
		}
		for word := range seen {
			scorer.frequency[word]++
		}
	}
	return scorer
}

func nameStem(word string) string {
	for _, ending := range []string{"iem", "ais", "aja", "aju", "ogo", "omu", "ami", "ah", "am", "as", "es", "is", "os", "us", "ai", "ie", "ii", "oj", "om", "se", "sa", "a", "e", "i", "o", "u", "s"} {
		if strings.HasSuffix(word, ending) && len([]rune(strings.TrimSuffix(word, ending))) >= 3 {
			return strings.TrimSuffix(word, ending)
		}
	}
	return word
}

func nameStems(text string) string {
	words := strings.Fields(text)
	for i, word := range words {
		words[i] = nameStem(word)
	}
	return strings.Join(words, " ")
}

func (s nameScorer) score(text, name string, aliases []string) (int, string) {
	best, quality := 0, ""
	for index, variant := range append([]string{name}, aliases...) {
		normalized := normalizeText(variant)
		words, required, covered, matched, level := 0, 0, 0, 0, 3
		for _, word := range strings.Fields(normalized) {
			if len([]rune(word)) < 3 {
				continue
			}
			words++
			distinctive := s.frequency[nameStem(word)] < 5
			if distinctive {
				required++
			}
			wordLevel := 0
			for _, query := range strings.Fields(text) {
				switch {
				case query == word:
					wordLevel = 3
				case nameStem(query) == nameStem(word):
					wordLevel = max(wordLevel, 2)
				case len([]rune(word)) >= 5 && len([]rune(query)) >= 5 && oneLetterApart(query, word):
					wordLevel = max(wordLevel, 1)
				case s.expanded && len([]rune(nameStem(word))) >= 5 && len([]rune(nameStem(query))) >= 5 && oneLetterApart(nameStem(query), nameStem(word)):
					wordLevel = max(wordLevel, 1)
				}
			}
			if wordLevel > 0 {
				matched++
				if distinctive {
					covered++
					level = min(level, wordLevel)
				}
			}
		}
		fullPhrase := phraseMatch(text, normalized)
		if matched == 0 || required > 0 && covered == 0 || index > 0 && matched != words {
			continue
		}
		if required == 0 {
			if !phraseMatch(nameStems(text), nameStems(normalized)) {
				continue
			}
			if !fullPhrase {
				level = 2
			}
		}
		score, label := covered*100/max(1, required)+matched, "partial"
		if covered == required {
			score += level * 10000
			label = []string{"", "typo", "stem", "exact"}[level]
		}
		if fullPhrase {
			score += 1000
		}
		if score > best {
			best, quality = score, label
		}
	}
	if best == 0 && s.expanded && s.shortenedNames(text)[normalizeText(name)] {
		return 1, "partial"
	}
	return best, quality
}

func (s nameScorer) shortenedNames(text string) map[string]bool {
	if cached, ok := s.shortNames[text]; ok {
		return cached
	}
	result := make(map[string]bool)
	for _, query := range strings.Fields(text) {
		q := []rune(nameStem(query))
		if len(q) < 5 || s.frequency[nameStem(query)] > 0 {
			continue
		}
		matches := make(map[string]bool)
		for name := range s.names {
			head, _, _ := strings.Cut(name, " ")
			h := []rune(nameStem(head))
			common := 0
			for common < min(len(q), len(h)) && q[common] == h[common] {
				common++
			}
			if common >= 5 && common*10 >= min(len(q), len(h))*7 && common*100 >= max(len(q), len(h))*45 {
				matches[name] = true
			}
		}
		if len(matches) <= 3 {
			for name := range matches {
				result[name] = true
			}
		}
	}
	s.shortNames[text] = result
	return result
}

func candidateStops(catalog *model.Catalog, text string, scorer nameScorer, shortRoutes map[string]struct{}) []StopCandidate {
	if catalog == nil {
		return nil
	}
	needle := normalizeText(text)
	var out []StopCandidate
	seen := make(map[string]bool)
	for _, stop := range catalog.Stops {
		id, name := strings.TrimSpace(stop.ID), strings.TrimSpace(stop.Name)
		if id == "" || name == "" || seen[id] {
			continue
		}
		seen[id] = true
		score, quality := scorer.score(needle, name, stopLocationAliases(name))
		if score == 0 && shortRoutes != nil {
			compatible := len(shortRoutes) == 0
			for _, route := range stop.RouteLabels {
				_, matched := shortRoutes[normalizeRouteLabel(route)]
				compatible = compatible || matched
			}
			head, _, _ := strings.Cut(normalizeText(name), " ")
			if compatible && len([]rune(head)) >= 3 && strings.IndexFunc(head, unicode.IsLetter) >= 0 && scorer.frequency[nameStem(head)] >= 5 && phraseMatch(nameStems(needle), nameStem(head)) {
				score, quality = 1, "partial"
			}
		}
		if score == 0 {
			continue
		}
		out = append(out, StopCandidate{ID: id, Name: name,
			Modes: append([]string(nil), stop.Modes...), RouteLabels: append([]string(nil), stop.RouteLabels...),
			Latitude: stop.Latitude, Longitude: stop.Longitude, Score: score, Quality: quality})
	}
	sort.Slice(out, func(i, j int) bool {
		if out[i].Score != out[j].Score {
			return out[i].Score > out[j].Score
		}
		if a, b := stopNameKey(out[i].Name), stopNameKey(out[j].Name); a != b {
			return a < b
		}
		return out[i].ID < out[j].ID
	})
	return out
}

func normalizeCandidateArea(area AreaCandidate) (AreaCandidate, error) {
	normalized, err := reports.NormalizeAreaReportInput(model.AreaReportInput{Latitude: area.Latitude, Longitude: area.Longitude,
		RadiusMeters: area.RadiusMeters, Description: areaPublicDescription(area)})
	if err != nil {
		return area, err
	}
	area.Latitude, area.Longitude, area.RadiusMeters = normalized.Latitude, normalized.Longitude, normalized.RadiusMeters
	return area, nil
}

func stopNameKey(name string) string { return normalizeText(name) }

func mentionedModes(text string) map[string]struct{} {
	out := make(map[string]struct{})
	for _, word := range strings.Fields(text) {
		word = strings.TrimLeft(word, "0123456789")
		switch {
		case strings.HasPrefix(word, "tram"):
			out["tram"] = struct{}{}
		case strings.HasPrefix(word, "trol"):
			out["trol"] = struct{}{}
		case strings.HasPrefix(word, "bus") || strings.HasPrefix(word, "autobus") || strings.HasPrefix(word, "avtobus"):
			out["bus"] = struct{}{}
		}
	}
	return out
}

func stopHasRoute(stop StopCandidate, route string) bool {
	for _, label := range stop.RouteLabels {
		if normalizeRouteLabel(label) == route {
			return true
		}
	}
	return false
}

func stopHasMode(stop StopCandidate, mode string) bool {
	for _, candidate := range stop.Modes {
		if strings.Contains(strings.ToLower(candidate), mode) {
			return true
		}
	}
	return false
}
