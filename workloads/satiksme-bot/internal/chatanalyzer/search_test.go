package chatanalyzer

import (
	"fmt"
	"testing"

	"satiksmebot/internal/model"
	"satiksmebot/internal/store"
)

func TestShortenedCompoundOffersOnlyBoundedAlternatives(t *testing.T) {
	catalog := &model.Catalog{}
	for i, name := range []string{"Marshmallowbridge", "Marshmallowgrove", "Marshmallowlane"} {
		catalog.Stops = append(catalog.Stops, model.Stop{ID: fmt.Sprint(i), Name: name, Latitude: 56.95, Longitude: 24.1})
	}
	catalog.Stops = append(catalog.Stops, model.Stop{ID: "other-platform", Name: "Marshmallowbridge", Latitude: 56.9501, Longitude: 24.1})
	input := BatchInput{Catalog: catalog, Messages: []store.ChatAnalyzerMessage{{Text: "Marshmallow"}}}
	rows := SearchLocations(input, hostQueries(input))
	if len(rows) != 3 {
		t.Fatalf("shortened name offered %d alternatives, want three", len(rows))
	}
	for _, row := range rows {
		if row.Quality != "partial" {
			t.Fatal("shortened evidence became exact")
		}
		if row.ID == "0" || row.ID == "other-platform" {
			t.Fatal("shortened name singled out a physical platform")
		}
	}
	catalog.Stops = append(catalog.Stops, model.Stop{ID: "fourth", Name: "Marshmallowpark", Latitude: 56.95, Longitude: 24.1})
	if got := SearchLocations(input, hostQueries(input)); len(got) != 0 {
		t.Fatal("overly ambiguous prefix was offered")
	}
}

func TestTypoAfterCaseEndingStillOffersWeakEvidence(t *testing.T) {
	catalog := &model.Catalog{Stops: []model.Stop{{ID: "synthetic", Name: "Copperwoods", Latitude: 56.95, Longitude: 24.1}}}
	input := BatchInput{Catalog: catalog, Messages: []store.ChatAnalyzerMessage{{Text: "copprwoode"}}}
	rows := SearchLocations(input, hostQueries(input))
	if len(rows) != 1 || rows[0].ID != "synthetic" || rows[0].Quality != "typo" {
		t.Fatal("one typo plus a case ending did not remain an offered weak match")
	}
}
