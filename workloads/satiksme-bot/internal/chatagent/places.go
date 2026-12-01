package chatagent

import (
	"context"
	"encoding/json"
	"os"
	"sort"
	"strings"

	"satiksmebot/internal/chatanalyzer"
	"satiksmebot/internal/model"
)

type Route struct {
	Label string `json:"label"`
	Mode  string `json:"mode"`
}

func LoadCatalog(path string) ([]Place, error) {
	b, err := os.ReadFile(path)
	if err != nil {
		return nil, err
	}
	var c model.Catalog
	if err = json.Unmarshal(b, &c); err != nil {
		return nil, err
	}
	routes := map[string][]Route{}
	for _, r := range c.Routes {
		for _, id := range r.StopIDs {
			routes[id] = append(routes[id], Route{r.Label, r.Mode})
		}
	}
	places := make([]Place, 0, len(c.Stops))
	for _, s := range c.Stops {
		places = append(places, Place{ID: s.ID, Name: s.Name, Kind: "stop", Routes: routes[s.ID]})
	}
	return places, nil
}

func Fold(s string) string { return chatanalyzer.Fold(s) }

func oneEdit(a, b string) bool {
	x, y := []rune(a), []rune(b)
	if len(x) > len(y) {
		x, y = y, x
	}
	if len(y)-len(x) > 1 {
		return false
	}
	i, j, edits := 0, 0, 0
	for i < len(x) && j < len(y) {
		if x[i] == y[j] {
			i++
			j++
			continue
		}
		edits++
		if edits > 1 {
			return false
		}
		if len(x) == len(y) {
			i++
		}
		j++
	}
	return edits+len(y)-j <= 1
}

func SearchPlaces(catalog []Place, text string) []Place {
	q := Fold(text)
	if q == "" {
		return []Place{}
	}
	type match struct {
		p    Place
		rank int
	}
	matches := []match{}
	for _, p := range catalog {
		n := Fold(p.Name)
		rank := 4
		switch {
		case n == q:
			rank = 0
		case strings.HasPrefix(n, q):
			rank = 1
		case strings.Contains(n, q):
			rank = 2
		default:
			for _, a := range strings.Fields(q) {
				for _, b := range strings.Fields(n) {
					if len([]rune(a)) >= 5 && len([]rune(b)) >= 5 && oneEdit(a, b) {
						rank = 3
					}
				}
			}
		}
		if rank < 4 {
			matches = append(matches, match{p, rank})
		}
	}
	sort.SliceStable(matches, func(i, j int) bool { return matches[i].rank < matches[j].rank })
	if len(matches) > 15 {
		matches = matches[:15]
	}
	out := make([]Place, 0, len(matches))
	for _, m := range matches {
		out = append(out, m.p)
	}
	return out
}

func StopsOnRoute(catalog []Place, route, mode string) []Place {
	out := []Place{}
	for _, p := range catalog {
		for _, r := range p.Routes {
			if strings.EqualFold(strings.TrimSpace(r.Label), strings.TrimSpace(route)) && strings.EqualFold(strings.TrimSpace(r.Mode), strings.TrimSpace(mode)) {
				out = append(out, p)
				break
			}
		}
	}
	return out
}

type placeTools struct {
	catalog   []Place
	raw       *model.Catalog
	incidents func(context.Context) ([]Place, error)
}

func NewPlaceTools(catalog []Place, incidents func(context.Context) ([]Place, error), raw ...*model.Catalog) Tools {
	t := placeTools{catalog: catalog, incidents: incidents}
	if len(raw) > 0 {
		t.raw = raw[0]
	}
	return t
}
func (t placeTools) SearchPlaces(_ context.Context, text string) ([]Place, error) {
	if t.raw == nil {
		return SearchPlaces(t.catalog, text), nil
	}
	rows := chatanalyzer.SearchLocations(chatanalyzer.BatchInput{Catalog: t.raw}, []string{text})
	out := make([]Place, 0, len(rows))
	for _, row := range rows {

		r := row
		label := row.Quality
		if label == "typo" {
			label = "near"
		}
		out = append(out, Place{ID: row.ID, Name: row.Name, Kind: row.Kind, Match: label, Blocked: row.Blocked, RadiusMeters: row.AgentRadius(), Row: &r})
	}
	return out, nil
}
func (t placeTools) StopsOnRoute(_ context.Context, route, mode string) ([]Place, error) {
	return StopsOnRoute(t.catalog, route, mode), nil
}
func (t placeTools) OpenIncidents(ctx context.Context) ([]Place, error) { return t.incidents(ctx) }
