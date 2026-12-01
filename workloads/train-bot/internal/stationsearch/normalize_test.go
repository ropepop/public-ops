package stationsearch

import "testing"

func TestNormalize(t *testing.T) {
	for input, want := range map[string]string{"Rīga": "riga", "  Ziemeļ-blāzma ": "ziemel blazma"} {
		if got := Normalize(input); got != want {
			t.Errorf("Normalize(%q) = %q, want %q", input, got, want)
		}
	}
}
