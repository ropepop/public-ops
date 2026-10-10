use super::types::*;
use crate::{
    live::Vehicle,
    model::{Catalog, IncidentSummary, Stop, find_stop, stop_alias},
};
use std::collections::{BTreeMap, HashSet};
use unicode_general_category::{GeneralCategory, get_general_category};
fn digit(c: char) -> bool {
    get_general_category(c) == GeneralCategory::DecimalNumber
}
fn letter(c: char) -> bool {
    matches!(
        get_general_category(c),
        GeneralCategory::UppercaseLetter
            | GeneralCategory::LowercaseLetter
            | GeneralCategory::TitlecaseLetter
            | GeneralCategory::ModifierLetter
            | GeneralCategory::OtherLetter
    )
}

pub fn build_candidate_context(
    catalog: Option<&Catalog>,
    vehicles: &[Vehicle],
    incidents: &[IncidentSummary],
    text: &str,
) -> CandidateContext {
    let stops = candidate_stops(catalog, text);
    CandidateContext {
        vehicles: Some(candidate_vehicles(
            catalog,
            vehicles,
            text,
            stops.as_deref().unwrap_or_default(),
        )),
        areas: candidate_areas(text, stops.as_deref().unwrap_or_default()),
        stops,
        incidents: Some(candidate_incidents(incidents, text)),
    }
}
pub fn build_stop_directory(catalog: Option<&Catalog>) -> Option<Vec<StopCandidate>> {
    let catalog = catalog?;
    let mut seen = HashSet::new();
    let mut items = Vec::new();
    for stop in catalog.stops.as_deref().unwrap_or_default() {
        let (id, name) = (stop.id.trim(), stop.name.trim());
        if id.is_empty() || name.is_empty() || !seen.insert(id) {
            continue;
        }
        items.push(StopCandidate {
            id: id.into(),
            name: name.into(),
            ..Default::default()
        });
    }
    items.sort_by(|a, b| a.name.cmp(&b.name).then(a.id.cmp(&b.id)));
    Some(items)
}
fn candidate_stops(catalog: Option<&Catalog>, text: &str) -> Option<Vec<StopCandidate>> {
    let catalog = catalog?;
    let stops = catalog.stops.as_deref().unwrap_or_default();
    let needle = normalize_text(text);
    let mut items = Vec::new();
    for stop in stops {
        let mut parts = vec![stop.id.as_str(), stop.live_id.as_str(), stop.name.as_str()];
        parts.extend(
            stop.route_labels
                .as_deref()
                .unwrap_or_default()
                .iter()
                .map(String::as_str),
        );
        parts.extend(stop_location_aliases(&stop.name));
        let candidate = normalize_text(&parts.join(" "));
        let name = normalize_text(&stop.name);
        let mut score = fuzzy_score(&needle, &candidate) + stop_name_token_boost(&needle, &name);
        if name.chars().count() >= 4 && needle.contains(&name) {
            score += 20;
        }
        if (score > 0 && weak_directional_central_match(&needle, &candidate))
            || (score <= 0 && stops.len() > 8)
        {
            continue;
        }
        items.push(StopCandidate {
            id: stop.id.trim().into(),
            name: stop.name.trim().into(),
            modes: stop.modes.clone(),
            route_labels: stop.route_labels.clone(),
            latitude: stop.latitude,
            longitude: stop.longitude,
            score,
        });
    }
    items.sort_by(|a, b| b.score.cmp(&a.score).then(a.name.cmp(&b.name)));
    items.truncate(8);
    Some(items)
}
pub(super) fn stop_location_aliases(name: &str) -> Vec<&'static str> {
    let name = normalize_text(name);
    if name.contains("centraltirgus") {
        vec![
            "central market",
            "centralais tirgus",
            "tirgus",
            "рынок",
            "центральный рынок",
            "центральном рынке",
            "centralny rynok",
            "pod mostom",
            "под мостом",
        ]
    } else if name.contains("centrala stacija") {
        vec![
            "central station",
            "railway station",
            "train station",
            "vokzal",
            "вокзал",
            "центральная станция",
            "центральный вокзал",
        ]
    } else if name.contains("autoosta") {
        vec!["bus station", "bus terminal", "автовокзал", "автостанция"]
    } else {
        Vec::new()
    }
}
pub(super) fn stop_name_token_boost(needle: &str, name: &str) -> i64 {
    name.split_whitespace()
        .filter(|v| !generic_stop_token(v) && v.chars().count() >= 5 && needle.contains(v))
        .count() as i64
        * 24
}
fn generic_stop_token(token: &str) -> bool {
    matches!(
        token,
        "iela" | "ielas" | "bulvaris" | "gatve" | "laukums" | "stacija" | "tirgus" | "parks"
    )
}
fn candidate_areas(text: &str, stops: &[StopCandidate]) -> Option<Vec<AreaCandidate>> {
    let scored: Vec<_> = stops
        .iter()
        .filter(|s| s.score > 0 && coordinates(s.latitude, s.longitude))
        .collect();
    if scored.is_empty() {
        return None;
    }
    let mut groups: BTreeMap<String, Vec<&StopCandidate>> = BTreeMap::new();
    for stop in &scored {
        let key = normalize_text(&stop.name);
        if !key.is_empty() {
            groups.entry(key).or_default().push(stop);
        }
    }
    let mut items = Vec::new();
    for (key, group) in groups {
        if group.len() < 2 {
            continue;
        }
        let lat = group.iter().map(|s| s.latitude).sum::<f64>() / group.len() as f64;
        let lon = group.iter().map(|s| s.longitude).sum::<f64>() / group.len() as f64;
        if !coordinates(lat, lon) {
            continue;
        }
        let distance = group
            .iter()
            .map(|s| distance_meters(lat, lon, s.latitude, s.longitude))
            .max()
            .unwrap_or_default();
        if distance > 500 {
            continue;
        }
        let score = 30 + group.iter().map(|s| s.score).sum::<i64>();
        let mut seen = HashSet::new();
        let names = group
            .iter()
            .filter(|s| seen.insert(&s.name))
            .map(|s| s.name.clone())
            .collect();
        let label = format!("{} area", group[0].name);
        items.push(AreaCandidate {
            id: format!("name:{}", key.replace(' ', "-")),
            description: area_description(text, &label),
            label,
            latitude: lat,
            longitude: lon,
            radius_meters: (distance + 100).clamp(250, 500),
            anchors: Some(names),
            score,
        });
    }
    let approx = looks_like_approximate_area_text(text);
    for stop in &scored {
        let label = format!("near {}", stop.name);
        items.push(AreaCandidate {
            id: format!("near:{}", stop.id),
            description: area_description(text, &label),
            label,
            latitude: stop.latitude,
            longitude: stop.longitude,
            radius_meters: if approx || stop.score < 8 { 500 } else { 250 },
            anchors: Some(vec![stop.name.clone()]),
            score: stop.score,
        });
    }
    if contains_any_normalized(text, &["starp", "between", "mezdu", "mezhdu", "между"]) {
        for left in 0..scored.len().min(4) {
            for right in left + 1..scored.len().min(4) {
                let (a, b) = (scored[left], scored[right]);
                let distance = distance_meters(a.latitude, a.longitude, b.latitude, b.longitude);
                if distance <= 0 || distance > 1000 {
                    continue;
                }
                let label = format!("between {} and {}", a.name, b.name);
                items.push(AreaCandidate {
                    id: format!("between:{}:{}", a.id, b.id),
                    description: area_description(text, &label),
                    label,
                    latitude: (a.latitude + b.latitude) / 2.,
                    longitude: (a.longitude + b.longitude) / 2.,
                    radius_meters: ((distance as f64 / 2.).round() as i64 + 100).clamp(250, 500),
                    anchors: Some(vec![a.name.clone(), b.name.clone()]),
                    score: a.score + b.score + 20,
                });
            }
        }
    }
    items.sort_by(|a, b| b.score.cmp(&a.score).then(a.id.cmp(&b.id)));
    items.truncate(6);
    let mut seen = HashSet::new();
    items.retain(|s| seen.insert(s.id.clone()));
    Some(items)
}
pub(super) fn looks_like_approximate_area_text(text: &str) -> bool {
    contains_any_normalized(
        text,
        &[
            "starp",
            "between",
            "mezdu",
            "mezhdu",
            "между",
            "posma",
            "rajona",
            "area",
            "nearby",
            "around",
            "tunel",
            "tunnel",
            "tilt",
            "bridge",
            "most",
            "мост",
            "под мостом",
            "zem tilta",
            "under bridge",
            "pirms",
            "pec",
            "after",
            "before",
            "posle",
            "peredish",
        ],
    )
}
pub(super) fn area_description(text: &str, fallback: &str) -> String {
    let mut clean = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if clean.is_empty() {
        clean = fallback.split_whitespace().collect::<Vec<_>>().join(" ");
    }
    if clean.is_empty() {
        clean = "approximate inspection area".into();
    }
    if clean.chars().count() > 160 {
        clean = clean.chars().take(157).collect::<String>() + "...";
    }
    clean
}
fn contains_any_normalized(text: &str, values: &[&str]) -> bool {
    let text = normalize_text(text);
    !text.is_empty() && values.iter().any(|s| text.contains(&normalize_text(s)))
}
fn candidate_vehicles(
    catalog: Option<&Catalog>,
    vehicles: &[Vehicle],
    text: &str,
    stops: &[StopCandidate],
) -> Vec<VehicleCandidate> {
    let needle = normalize_text(text);
    let routes = route_labels(&needle);
    let mut seen = HashSet::new();
    let matches: Vec<_> = stops
        .iter()
        .filter_map(|s| catalog.and_then(|c| find_stop(c, &s.id)))
        .filter(|s| !s.id.trim().is_empty() && seen.insert(s.id.trim()))
        .collect();
    let mut items = Vec::new();
    for vehicle in vehicles {
        let scope_id = vehicle_scope_id(vehicle);
        let destination = if vehicle.destination.trim().is_empty() {
            vehicle_destination(catalog, vehicle)
        } else {
            vehicle.destination.trim().into()
        };
        let candidate = normalize_text(
            &[
                &scope_id,
                &vehicle.id,
                &vehicle.vehicle_code,
                &vehicle.mode,
                &vehicle.route_label,
                &vehicle.direction,
                &destination,
                &vehicle.stop_id,
                &vehicle.stop_name,
                &vehicle.live_row_id,
            ]
            .map(String::as_str)
            .join(" "),
        );
        let mut score = fuzzy_score(&needle, &candidate);
        if routes.contains(&normalize_route(&vehicle.route_label)) {
            score += 60;
        }
        let (matched, distance, stop_score) = best_vehicle_stop(vehicle, &matches);
        score += stop_score;
        if score <= 0 && vehicles.len() > 8 {
            continue;
        }
        items.push(VehicleCandidate {
            public_vehicle_id: crate::live::public_vehicle_id(vehicle, 0),
            id: scope_id,
            mode: vehicle.mode.trim().into(),
            route_label: vehicle.route_label.trim().into(),
            direction: vehicle.direction.trim().into(),
            destination,
            stop_id: vehicle.stop_id.trim().into(),
            stop_name: vehicle.stop_name.trim().into(),
            departure_seconds: vehicle.arrival_seconds,
            live_row_id: vehicle.live_row_id.trim().into(),
            latitude: vehicle.latitude,
            longitude: vehicle.longitude,
            matched_stop_id: matched.map(|s| s.id.trim()).unwrap_or_default().into(),
            matched_stop_name: matched.map(|s| s.name.trim()).unwrap_or_default().into(),
            distance_meters: distance,
            score,
        });
    }
    items.sort_by(|a, b| b.score.cmp(&a.score).then(a.id.cmp(&b.id)));
    items.truncate(8);
    items
}
fn vehicle_scope_id(v: &Vehicle) -> String {
    if !v.live_row_id.trim().is_empty() {
        format!(
            "live:{}:{}:{}:{}",
            lower(v.mode.trim()),
            v.route_label.trim(),
            v.direction.trim(),
            v.live_row_id.trim()
        )
    } else {
        format!(
            "fallback:{}:{}:{}:{}",
            lower(v.mode.trim()),
            v.route_label.trim(),
            v.direction.trim(),
            lower(v.destination.trim())
        )
    }
}
fn vehicle_destination(catalog: Option<&Catalog>, v: &Vehicle) -> String {
    let Some(catalog) = catalog else {
        return String::new();
    };
    let route = normalize_route(&v.route_label);
    let mode = lower(v.mode.trim());
    if route.is_empty() {
        return String::new();
    }
    let matches: Vec<_> = catalog
        .routes
        .as_deref()
        .unwrap_or_default()
        .iter()
        .filter(|r| {
            normalize_route(&r.label) == route
                && (r.mode.is_empty() || mode.is_empty() || lower(r.mode.trim()) == mode)
        })
        .collect();
    if matches.is_empty() {
        return String::new();
    }
    let index =
        usize::from(lower(v.direction.replace('>', "-").trim()) == "b-a" && matches.len() > 1);
    matches[index]
        .name
        .split('-')
        .next_back()
        .unwrap_or_default()
        .trim()
        .into()
}
fn best_vehicle_stop<'a>(v: &Vehicle, stops: &[&'a Stop]) -> (Option<&'a Stop>, i64, i64) {
    let (mut best, mut best_distance, mut best_score) = (None, 0, 0);
    for stop in stops {
        let (mut score, mut distance) = (0, 0);
        let alias_equal = |a: &str, b: &str| {
            !a.trim().is_empty() && !b.trim().is_empty() && stop_alias(a) == stop_alias(b)
        };
        if !stop.id.is_empty()
            && (alias_equal(&v.stop_id, &stop.id) || alias_equal(&v.stop_id, &stop.live_id))
        {
            score = 70;
        } else if coordinates(v.latitude, v.longitude) && coordinates(stop.latitude, stop.longitude)
        {
            distance = distance_meters(v.latitude, v.longitude, stop.latitude, stop.longitude);
            score = match distance {
                ..=150 => 55,
                151..=300 => 45,
                301..=600 => 30,
                601..=1000 => 15,
                _ => 0,
            };
        }
        if score > best_score {
            best = Some(*stop);
            best_distance = distance;
            best_score = score;
        }
    }
    (best, best_distance, best_score)
}
pub(super) fn route_labels(text: &str) -> HashSet<String> {
    text.split_whitespace()
        .filter_map(|s| {
            let word = match s {
                "edinice" | "edinica" | "pervom" | "pervoi" => "1",
                "dvoike" | "dvoika" | "dvojke" | "dvojka" => "2",
                "troike" | "troika" | "trojke" | "trojka" => "3",
                "cetverke" | "cetverka" | "chetverke" | "chetverka" => "4",
                "paterke" | "paterka" | "pjaterke" | "pjaterka" => "5",
                "sesterke" | "sesterka" | "shesterke" | "shesterka" => "6",
                "semerke" | "semerka" => "7",
                "vosmerke" | "vosmerka" => "8",
                "devatke" | "devatka" | "devyatke" | "devyatka" => "9",
                _ => "",
            };
            if !word.is_empty() {
                return Some(word.into());
            }
            let label = normalize_route(s);
            let digits = label.chars().filter(|c| digit(*c)).count();
            (1..=3).contains(&digits).then_some(label)
        })
        .collect()
}
pub(super) fn normalize_route(s: &str) -> String {
    s.chars()
        .map(|c| {
            let mut upper = c.to_uppercase();
            let first = upper.next().unwrap_or(c);
            if upper.next().is_some() { c } else { first }
        })
        .map(|c| match c {
            'Т' => 'T',
            'А' => 'A',
            c => c,
        })
        .filter(|c| letter(*c) || digit(*c))
        .collect()
}
fn coordinates(lat: f64, lon: f64) -> bool {
    lat != 0. && lon != 0.
}
fn distance_meters(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> i64 {
    let rad = |v: f64| v * std::f64::consts::PI / 180.;
    let (a, b, d, e) = (rad(lat1), rad(lat2), rad(lat2 - lat1), rad(lon2 - lon1));
    let h = (d / 2.).sin() * (d / 2.).sin() + a.cos() * b.cos() * (e / 2.).sin() * (e / 2.).sin();
    let n = (6371000. * 2. * h.sqrt().atan2((1. - h).sqrt())).round();
    if n.is_nan() || n >= i64::MAX as f64 || n < i64::MIN as f64 {
        i64::MIN
    } else {
        n as i64
    }
}
fn candidate_incidents(incidents: &[IncidentSummary], text: &str) -> Vec<IncidentCandidate> {
    let needle = normalize_text(text);
    let mut items = Vec::new();
    for item in incidents {
        let text = normalize_text(
            &[
                &item.id,
                &item.scope,
                &item.subject_id,
                &item.subject_name,
                &item.stop_id,
                &item.last_report_name,
            ]
            .map(String::as_str)
            .join(" "),
        );
        let score = fuzzy_score(&needle, &text);
        if score <= 0 || weak_directional_central_match(&needle, &text) {
            continue;
        }
        items.push(IncidentCandidate {
            id: item.id.trim().into(),
            scope: item.scope.trim().into(),
            subject_name: item.subject_name.trim().into(),
            subject_id: item.subject_id.trim().into(),
            stop_id: item.stop_id.trim().into(),
            score,
        });
    }
    items.sort_by(|a, b| b.score.cmp(&a.score).then(a.id.cmp(&b.id)));
    items.truncate(8);
    items
}
fn weak_directional_central_match(text: &str, candidate: &str) -> bool {
    contains_any_normalized(
        text,
        &[
            "iz centra",
            "no centra",
            "uz centru",
            "lidz centram",
            "centra virziena",
            "centra virziens",
            "from center",
            "from centre",
            "towards center",
            "towards centre",
            "to center",
            "to centre",
            "ot centra",
            "v centr",
            "do centra",
        ],
    ) && !contains_any_normalized(
        text,
        &[
            "centraltirgus",
            "centralais tirgus",
            "central market",
            "tirgus",
            "rinok",
            "centrala stacija",
            "central station",
            "vokzal",
            "stacija",
        ],
    ) && contains_any_normalized(
        candidate,
        &["centraltirgus", "centrala stacija", "central station"],
    )
}
pub(super) fn lower(s: &str) -> String {
    s.chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}
pub(super) fn normalize_text(value: &str) -> String {
    let mut out = String::new();
    for c in value.chars() {
        let c = c.to_lowercase().next().unwrap_or(c);
        let c = match c {
            'ā' | 'а' | 'я' => 'a',
            'č' | 'ц' | 'ч' => 'c',
            'ē' | 'е' | 'ё' | 'э' => 'e',
            'ģ' | 'г' => 'g',
            'ī' | 'и' | 'й' | 'ы' => 'i',
            'ķ' | 'к' => 'k',
            'ļ' | 'л' => 'l',
            'ņ' | 'н' => 'n',
            'š' | 'ш' | 'щ' | 'с' => 's',
            'ū' | 'у' | 'ю' => 'u',
            'ž' | 'ж' | 'з' => 'z',
            'б' => 'b',
            'в' => 'v',
            'д' => 'd',
            'м' => 'm',
            'о' => 'o',
            'п' => 'p',
            'р' => 'r',
            'т' => 't',
            'ф' => 'f',
            'х' => 'h',
            'ь' | 'ъ' => continue,
            c => c,
        };
        if letter(c) || digit(c) {
            out.push(c);
        } else if !out.ends_with(' ') {
            out.push(' ');
        }
    }
    out.trim().into()
}
pub(super) fn fuzzy_score(needle: &str, candidate: &str) -> i64 {
    let (needle, candidate) = (needle.trim(), candidate.trim());
    if needle.is_empty() || candidate.is_empty() {
        return 0;
    }
    let mut score = if candidate.contains(needle) || needle.contains(candidate) {
        8
    } else {
        0
    };
    for token in needle.split_whitespace() {
        if token.chars().count() < 3
            || generic_stop_token(token)
            || matches!(
                token,
                "tira"
                    | "cisto"
                    | "chisto"
                    | "clean"
                    | "dirty"
                    | "griazno"
                    | "grjazno"
                    | "netiru"
                    | "netirs"
                    | "virziena"
                    | "virziens"
                    | "storonu"
                    | "centra"
                    | "centru"
                    | "center"
                    | "centre"
                    | "kontrole"
                    | "kontrolleri"
                    | "controlleri"
                    | "controllers"
                    | "reid"
                    | "raid"
            )
        {
            continue;
        }
        for word in candidate.split_whitespace() {
            if word.chars().count() < 3 {
                continue;
            }
            if word.contains(token) || token.contains(word) {
                score += 3;
            } else if word.chars().count() >= 4 && levenshtein_within(token, word) {
                score += 1;
            }
        }
    }
    score
}
fn levenshtein_within(a: &str, b: &str) -> bool {
    let (a, b) = (a.chars().collect::<Vec<_>>(), b.chars().collect::<Vec<_>>());
    if a.len().abs_diff(b.len()) > 2 {
        return false;
    }
    let mut prev: Vec<_> = (0..=b.len()).collect();
    for (i, ra) in a.iter().enumerate() {
        let mut curr = vec![i + 1; b.len() + 1];
        for (j, rb) in b.iter().enumerate() {
            curr[j + 1] = (curr[j] + 1)
                .min(prev[j + 1] + 1)
                .min(prev[j] + usize::from(ra != rb));
        }
        if *curr.iter().min().unwrap() > 2 {
            return false;
        }
        prev = curr;
    }
    prev[b.len()] <= 2
}
