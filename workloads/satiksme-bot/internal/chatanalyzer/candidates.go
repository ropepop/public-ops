package chatanalyzer

import (
	"math"
	"slices"
	"strings"
	"unicode"

	"satiksmebot/internal/live"
	"satiksmebot/internal/model"
)

func candidateVehicles(catalog *model.Catalog, vehicles []model.LiveVehicle, text string, stops []StopCandidate, scorer nameScorer) []VehicleCandidate {
	needle := normalizeText(text)
	// Whole-message search: only a route said as a route counts, never a bare number such as "2 inspectors".
	routeMentions := statedRoutes(text, catalog)
	out := make([]VehicleCandidate, 0, len(vehicles))
	for _, vehicle := range vehicles {
		identityMatch := false
		for _, code := range []string{vehicle.VehicleCode, vehicle.LiveRowID} {
			clean := normalizeText(code)
			identityMatch = identityMatch || len([]rune(clean)) >= 4 && phraseMatch(needle, clean)
		}
		if !identityMatch {
			continue
		}
		scopeID := vehicleScopeCandidateID(vehicle)
		destination := strings.TrimSpace(vehicle.Destination)
		if destination == "" {
			destination = vehicleDestinationFromCatalog(catalog, vehicle)
		}
		candidateText := strings.Join([]string{
			scopeID,
			vehicle.ID,
			vehicle.VehicleCode,
			vehicle.Mode,
			vehicle.RouteLabel,
			vehicle.Direction,
			destination,
			vehicle.StopID,
			vehicle.StopName,
			vehicle.LiveRowID,
		}, " ")
		score, _ := scorer.score(needle, candidateText, nil)
		if _, ok := routeMentions[normalizeRouteLabel(vehicle.RouteLabel)]; ok {
			score += 60
		}
		stopScore := 0
		for _, candidate := range stops {
			stop, ok := model.FindStopByAnyID(catalog, candidate.ID)
			if !ok || strings.TrimSpace(stop.ID) == "" {
				continue
			}
			matched := 0
			if model.StopAliasEqual(vehicle.StopID, stop.ID) || model.StopAliasEqual(vehicle.StopID, stop.LiveID) {
				matched = 70
			} else if hasCoordinates(vehicle.Latitude, vehicle.Longitude) && hasCoordinates(stop.Latitude, stop.Longitude) {
				switch distance := int(math.Round(distanceMetersExact(vehicle.Latitude, vehicle.Longitude, stop.Latitude, stop.Longitude))); {
				case distance <= 150:
					matched = 55
				case distance <= 300:
					matched = 45
				case distance <= 600:
					matched = 30
				case distance <= 1000:
					matched = 15
				}
			}
			stopScore = max(stopScore, matched)
		}
		score += stopScore
		if score <= 0 {
			continue
		}
		out = append(out, VehicleCandidate{
			PublicVehicleID:  live.PublicVehicleID(vehicle, 0),
			SnapshotAt:       vehicle.UpdatedAt,
			ID:               scopeID,
			Mode:             strings.TrimSpace(vehicle.Mode),
			RouteLabel:       strings.TrimSpace(vehicle.RouteLabel),
			Direction:        strings.TrimSpace(vehicle.Direction),
			Destination:      destination,
			StopID:           strings.TrimSpace(vehicle.StopID),
			StopName:         strings.TrimSpace(vehicle.StopName),
			DepartureSeconds: vehicle.ArrivalSeconds,
			LiveRowID:        strings.TrimSpace(vehicle.LiveRowID),
			Latitude:         vehicle.Latitude,
			Longitude:        vehicle.Longitude,
			Score:            score,
		})
	}
	return out
}

func routeLabelsFromText(normalized string, catalog *model.Catalog) map[string]struct{} {
	out := make(map[string]struct{})
	for _, token := range strings.Fields(normalized) {
		if label, ok := routeWordLabel(token); ok {
			out[label] = struct{}{}
			continue
		}
		label := normalizeRouteLabel(token)
		if label == "" {
			continue
		}
		digits := 0
		for _, r := range label {
			if unicode.IsDigit(r) {
				digits++
			}
		}
		if digits == 0 || digits > 3 {
			continue
		}
		if catalog != nil && strings.HasSuffix(label, "I") && strings.Trim(strings.TrimSuffix(label, "I"), "0123456789") == "" {
			base := strings.TrimSuffix(label, "I")
			exact, baseExists := false, false
			for _, route := range catalog.Routes {
				realLabel := normalizeRouteLabel(route.Label)
				if normalizeRouteLabel(normalizeText(route.Label)) == label {
					out[realLabel] = struct{}{}
					exact = true
				}
				baseExists = baseExists || realLabel == base
			}
			// A real full label wins before the reviewed numeric и/i inflection.
			if exact {
				continue
			}
			if baseExists {
				label = base
			}
		}
		out[label] = struct{}{}
	}
	return out
}

func routeWordLabel(token string) (string, bool) {
	switch token {
	case "edinice", "edinica", "pervom", "pervoi":
		return "1", true
	case "dvoike", "dvoika", "dvojke", "dvojka":
		return "2", true
	case "troike", "troika", "trojke", "trojka":
		return "3", true
	case "cetverke", "cetverka", "chetverke", "chetverka":
		return "4", true
	case "paterke", "paterka", "pjaterke", "pjaterka":
		return "5", true
	case "sesterke", "sesterka", "shesterke", "shesterka":
		return "6", true
	case "semerke", "semerka":
		return "7", true
	case "vosmerke", "vosmerka":
		return "8", true
	case "devatke", "devatka", "devyatke", "devyatka":
		return "9", true
	default:
		return "", false
	}
}

func normalizeRouteLabel(value string) string {
	value = strings.TrimSpace(strings.ToUpper(value))
	value = strings.NewReplacer("Т", "T", "А", "A").Replace(value)
	var b strings.Builder
	for _, r := range value {
		if unicode.IsDigit(r) || unicode.IsLetter(r) {
			b.WriteRune(r)
		}
	}
	return b.String()
}

func vehicleDestinationFromCatalog(catalog *model.Catalog, vehicle model.LiveVehicle) string {
	if catalog == nil {
		return ""
	}
	routeLabel := normalizeRouteLabel(vehicle.RouteLabel)
	mode := strings.ToLower(strings.TrimSpace(vehicle.Mode))
	if routeLabel == "" {
		return ""
	}
	matches := make([]model.Route, 0, 2)
	for _, route := range catalog.Routes {
		if normalizeRouteLabel(route.Label) != routeLabel {
			continue
		}
		if route.Mode != "" && mode != "" && strings.ToLower(strings.TrimSpace(route.Mode)) != mode {
			continue
		}
		matches = append(matches, route)
	}
	if len(matches) == 0 {
		return ""
	}
	index := 0
	if normalizeVehicleDirection(vehicle.Direction) == "b-a" && len(matches) > 1 {
		index = 1
	}
	return destinationFromRouteName(matches[index].Name)
}

func destinationFromRouteName(name string) string {
	parts := strings.Split(name, "-")
	if len(parts) < 2 {
		return strings.TrimSpace(name)
	}
	return strings.TrimSpace(parts[len(parts)-1])
}

func normalizeVehicleDirection(value string) string {
	return strings.ToLower(strings.TrimSpace(strings.ReplaceAll(value, ">", "-")))
}

func hasCoordinates(latitude, longitude float64) bool {
	return !math.IsNaN(latitude) && !math.IsInf(latitude, 0) && !math.IsNaN(longitude) && !math.IsInf(longitude, 0) &&
		latitude >= -90 && latitude <= 90 && longitude >= -180 && longitude <= 180 && latitude != 0 && longitude != 0
}

func distanceMetersExact(lat1, lon1, lat2, lon2 float64) float64 {
	const earthRadiusMeters = 6371000.0
	toRadians := func(value float64) float64 {
		return value * math.Pi / 180
	}
	phi1 := toRadians(lat1)
	phi2 := toRadians(lat2)
	deltaPhi := toRadians(lat2 - lat1)
	deltaLambda := toRadians(lon2 - lon1)
	a := math.Sin(deltaPhi/2)*math.Sin(deltaPhi/2) +
		math.Cos(phi1)*math.Cos(phi2)*math.Sin(deltaLambda/2)*math.Sin(deltaLambda/2)
	return earthRadiusMeters * 2 * math.Atan2(math.Sqrt(a), math.Sqrt(math.Max(0, 1-a)))
}

func vehicleScopeCandidateID(vehicle model.LiveVehicle) string {
	if liveRowID := strings.TrimSpace(vehicle.LiveRowID); liveRowID != "" {
		return strings.Join([]string{
			"live",
			strings.ToLower(strings.TrimSpace(vehicle.Mode)),
			strings.TrimSpace(vehicle.RouteLabel),
			strings.TrimSpace(vehicle.Direction),
			liveRowID,
		}, ":")
	}
	return strings.Join([]string{
		"fallback",
		strings.ToLower(strings.TrimSpace(vehicle.Mode)),
		strings.TrimSpace(vehicle.RouteLabel),
		strings.TrimSpace(vehicle.Direction),
		strings.ToLower(strings.TrimSpace(vehicle.Destination)),
	}, ":")
}

var textReplacer = strings.NewReplacer(
	"ā", "a", "č", "c", "ē", "e", "ģ", "g", "ī", "i", "ķ", "k", "ļ", "l", "ņ", "n", "š", "s", "ū", "u", "ž", "z",
	"а", "a", "б", "b", "в", "v", "г", "g", "д", "d", "е", "e", "ё", "e", "ж", "z", "з", "z", "и", "i", "й", "i",
	"к", "k", "л", "l", "м", "m", "н", "n", "о", "o", "п", "p", "р", "r", "с", "s", "т", "t", "у", "u", "ф", "f",
	"х", "h", "ц", "c", "ч", "c", "ш", "s", "щ", "s", "ы", "i", "э", "e", "ь", "", "ъ", "",
)

func Fold(value string) string { return normalizeText(value) }

func normalizeText(value string) string {
	var transliterated strings.Builder
	var previous rune
	for _, r := range strings.ToLower(value) {
		if r == 'я' || r == 'ю' {
			if !unicode.IsLetter(previous) || strings.ContainsRune("aeiouyаеёиоуыэюяьъ", previous) {
				transliterated.WriteByte('j')
			}
			if r == 'я' {
				transliterated.WriteByte('a')
			} else {
				transliterated.WriteByte('u')
			}
		} else {
			transliterated.WriteRune(r)
		}
		previous = r
	}
	var out strings.Builder
	for _, r := range textReplacer.Replace(transliterated.String()) {
		if unicode.IsLetter(r) || unicode.IsDigit(r) {
			out.WriteRune(r)
		} else {
			out.WriteByte(' ')
		}
	}
	return strings.Join(strings.Fields(out.String()), " ")
}

func oneLetterApart(a, b string) bool {
	ar, br := []rune(a), []rune(b)
	if len(ar) > len(br) {
		ar, br = br, ar
	}
	if len(br)-len(ar) > 1 {
		return false
	}
	i := 0
	for i < len(ar) && ar[i] == br[i] {
		i++
	}
	if len(ar) == len(br) {
		return i < len(ar) && slices.Equal(ar[i+1:], br[i+1:])
	}
	return slices.Equal(ar[i:], br[i+1:])
}
