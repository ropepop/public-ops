use crate::domain::{RouteCheckInRoute, Station, TrainInstance, TrainStop, normalize_station};
use std::collections::{BTreeMap, HashMap, HashSet};

const SEEDS: [(&str, &str, &[&str]); 5] = [
    (
        "riga-tukums-jurmala",
        "Rīga - Jūrmala - Tukums",
        &["tukums", "jurmala", "dubulti", "sloka", "kemeri"],
    ),
    (
        "riga-skulte",
        "Rīga - Skulte",
        &["skulte", "saulkrasti", "carnikava"],
    ),
    (
        "riga-sigulda-valga",
        "Rīga - Sigulda - Valga",
        &["sigulda", "cesis", "valmiera", "valga", "valka", "ligatne"],
    ),
    (
        "riga-jelgava-liepaja",
        "Rīga - Jelgava - Liepāja",
        &[
            "jelgava", "dobele", "saldus", "liepaja", "biksti", "skundra",
        ],
    ),
    (
        "riga-aizkraukle-east",
        "Rīga - Aizkraukle - Austrumi",
        &[
            "aizkraukle",
            "ogre",
            "lielvarde",
            "kegums",
            "krustpils",
            "jekabpils",
            "daugavpils",
            "kraslava",
            "indra",
            "rezekne",
            "zilupe",
            "madona",
            "gulbene",
        ],
    ),
];
pub fn build(
    stations: &[Station],
    trains: &[TrainInstance],
    stops: &[TrainStop],
) -> Vec<RouteCheckInRoute> {
    let mut by_id = HashMap::new();
    let mut by_name = HashMap::new();
    for station in stations {
        let id = station.id.trim();
        if id.is_empty() {
            continue;
        }
        by_id.insert(id.to_string(), station);
        if !station.name.trim().is_empty() {
            by_name.insert(normalize_station(&station.name), id.to_string());
        }
        if !station.normalized_key.is_empty() {
            by_name.insert(normalize_station(&station.normalized_key), id.to_string());
        }
    }
    let display = |id: &str| {
        by_id
            .get(id)
            .map(|s| s.name.trim())
            .filter(|v| !v.is_empty())
            .unwrap_or(id)
            .to_string()
    };
    let mut grouped: HashMap<String, Vec<TrainStop>> = HashMap::new();
    for stop in stops {
        if stop.train_instance_id.trim().is_empty() || stop.station_id.trim().is_empty() {
            continue;
        }
        let mut stop = stop.clone();
        if stop.station_name.trim().is_empty() {
            stop.station_name = display(stop.station_id.trim());
        }
        grouped
            .entry(stop.train_instance_id.trim().into())
            .or_default()
            .push(stop);
    }
    for stops in grouped.values_mut() {
        sort_stops(stops);
    }
    let mut trains: Vec<_> = trains.iter().collect();
    trains.sort_by(|a, b| a.departure_at.cmp(&b.departure_at).then(a.id.cmp(&b.id)));
    let normalized = |train: &TrainInstance| -> Vec<TrainStop> {
        if let Some(stops) = grouped.get(&train.id).filter(|s| !s.is_empty()) {
            return stops.clone();
        }
        [(&train.from_station, 1), (&train.to_station, 2)]
            .iter()
            .filter_map(|(name, seq)| {
                by_name.get(&normalize_station(name)).map(|id| TrainStop {
                    train_instance_id: train.id.clone(),
                    station_id: id.clone(),
                    station_name: display(id),
                    seq: *seq,
                    ..Default::default()
                })
            })
            .collect()
    };
    let mut seeded: Vec<_> = SEEDS.iter().map(|_| BTreeMap::new()).collect();
    for train in &trains {
        let stops = normalized(train);
        if stops.is_empty() {
            continue;
        }
        let search = std::iter::once(normalize_station(&train.from_station))
            .chain(std::iter::once(normalize_station(&train.to_station)))
            .chain(stops.iter().map(|s| normalize_station(&s.station_name)))
            .collect::<Vec<_>>()
            .join(" ");
        for (index, (_, _, words)) in SEEDS.iter().enumerate() {
            if words.iter().any(|w| search.contains(&normalize_station(w))) {
                add_stops(&mut seeded[index], &stops);
            }
        }
    }
    let finalize = |orders: BTreeMap<String, i64>,
                    id: String,
                    name: String,
                    supplemental: bool|
     -> RouteCheckInRoute {
        let mut ids: Vec<_> = orders.keys().cloned().collect();
        ids.sort_by(|a, b| orders[a].cmp(&orders[b]).then(display(a).cmp(&display(b))));
        let names = ids.iter().map(|id| display(id)).collect();
        RouteCheckInRoute {
            id,
            name,
            station_count: ids.len() as i64,
            station_ids: ids,
            station_names: names,
            supplemental,
        }
    };
    let mut covered = HashSet::new();
    let mut routes = vec![];
    for (index, orders) in seeded.into_iter().enumerate() {
        if orders.is_empty() {
            continue;
        }
        let route = finalize(orders, SEEDS[index].0.into(), SEEDS[index].1.into(), false);
        covered.extend(route.station_ids.clone());
        routes.push(route);
    }
    loop {
        let mut uncovered: Vec<_> = stations
            .iter()
            .map(|s| s.id.trim())
            .filter(|id| !id.is_empty() && !covered.contains(*id))
            .collect();
        uncovered.sort();
        if uncovered.is_empty() {
            break;
        }
        let uncovered_set: HashSet<_> = uncovered.iter().copied().collect();
        let mut best = None;
        let mut count = 0;
        for train in &trains {
            let stops = normalized(train);
            let n = stops
                .iter()
                .filter(|s| uncovered_set.contains(s.station_id.trim()))
                .count();
            if n > count {
                count = n;
                best = Some((*train, stops));
            }
        }
        let mut orders = BTreeMap::new();
        let route = match best {
            Some((train, stops)) => {
                add_stops(&mut orders, &stops);
                finalize(
                    orders,
                    format!(
                        "route-{}",
                        slug(&format!("{}-{}", train.from_station, train.to_station))
                    ),
                    format!("{} - {}", train.from_station, train.to_station)
                        .trim()
                        .into(),
                    true,
                )
            }
            None => {
                let id = uncovered[0];
                orders.insert(id.into(), 1);
                finalize(orders, format!("station-{}", slug(id)), display(id), true)
            }
        };
        covered.extend(route.station_ids.clone());
        routes.push(route);
    }
    let mut seen = HashMap::new();
    for route in &mut routes {
        let base = if route.id.is_empty() {
            "route"
        } else {
            &route.id
        }
        .to_string();
        let count = seen.entry(base.clone()).or_insert(0);
        *count += 1;
        if *count > 1 {
            route.id = format!("{base}-{}", slug(&route.name));
        }
    }
    routes
}
fn sort_stops(stops: &mut [TrainStop]) {
    stops.sort_by(|a, b| a.seq.cmp(&b.seq).then(a.station_id.cmp(&b.station_id)));
}
fn add_stops(orders: &mut BTreeMap<String, i64>, stops: &[TrainStop]) {
    for (index, stop) in stops.iter().enumerate() {
        let id = stop.station_id.trim();
        if id.is_empty() {
            continue;
        }
        let seq = if stop.seq > 0 {
            stop.seq
        } else {
            index as i64 + 1
        };
        orders
            .entry(id.into())
            .and_modify(|old| *old = (*old).min(seq))
            .or_insert(seq);
    }
}
fn slug(raw: &str) -> String {
    let value = normalize_station(raw);
    if value.is_empty() {
        return "route".into();
    }
    value
        .chars()
        .map(|c| {
            if c.is_ascii_lowercase() || c.is_ascii_digit() {
                c
            } else {
                '-'
            }
        })
        .collect::<String>()
        .trim_matches('-')
        .into()
}
