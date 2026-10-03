use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    fs,
    io::{self, Cursor, Read, Write},
};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Catalog {
    generated_at: DateTime<Utc>,
    stops: Vec<Stop>,
    routes: Vec<Route>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Stop {
    id: String,
    live_id: String,
    name: String,
    latitude: f64,
    longitude: f64,
    modes: Option<Vec<String>>,
    route_labels: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    nearby_stop_ids: Option<Vec<String>>,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Route {
    label: String,
    mode: String,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    stop_ids: Option<Vec<String>>,
}

impl Route {
    fn key(&self) -> String {
        format!(
            "{}|{}|{}",
            self.mode.trim(),
            self.label.trim(),
            self.name.trim()
        )
    }
}

struct GtfsStop {
    name: String,
    latitude: f64,
    longitude: f64,
}

pub fn run() -> Result<()> {
    let paths: Vec<_> = std::env::args_os().skip(1).collect();
    ensure!(
        paths.len() == 3,
        "usage: satiksme-catalog <stops.txt> <routes.txt> <gtfs.zip-or-empty>"
    );
    let stops = fs::read(&paths[0]).context("read stops")?;
    let routes = fs::read(&paths[1]).context("read routes")?;
    // A missing optional GTFS mirror has always meant source-only operation.
    let gtfs = fs::read(&paths[2]).unwrap_or_default();
    let catalog = build(&stops, &routes, &gtfs)?;
    let mut output = io::stdout().lock();
    serde_json::to_writer(&mut output, &catalog)?;
    output.write_all(b"\n")?;
    Ok(())
}

fn optional(values: Vec<String>) -> Option<Vec<String>> {
    if values.is_empty() {
        None
    } else {
        Some(values)
    }
}

fn split_ids(raw: &str) -> Option<Vec<String>> {
    optional(
        raw.split(',')
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_owned)
            .collect(),
    )
}

fn number(raw: &str) -> f64 {
    raw.trim().parse().unwrap_or(0.0)
}

fn coordinate(raw: &str) -> f64 {
    let value = number(raw);
    if value.is_infinite()
        && !raw
            .trim()
            .trim_start_matches(['+', '-'])
            .eq_ignore_ascii_case("inf")
        && !raw
            .trim()
            .trim_start_matches(['+', '-'])
            .eq_ignore_ascii_case("infinity")
    {
        return 0.0;
    }
    if value > 1000.0 {
        value / 100_000.0
    } else {
        value
    }
}

fn first<'a>(values: &[&'a str]) -> &'a str {
    values
        .iter()
        .map(|s| s.trim())
        .find(|s| !s.is_empty())
        .unwrap_or("")
}

fn cell(row: &csv::StringRecord, index: usize) -> &str {
    row.get(index).unwrap_or("").trim()
}

// GTFS uses Go's strict quote contract.
fn validate_quotes(data: &[u8]) -> Result<()> {
    let mut state = 0;
    for &byte in data {
        state = match (state, byte) {
            (0, b'"') => 2,
            (0 | 1, b',' | b'\n') => 0,
            (1, b'"') => bail!("invalid CSV: bare quote"),
            (0 | 1, _) => 1,
            (2, b'"') => 3,
            (2, _) => 2,
            (3, b'"') => 2,
            (3, b',' | b'\n') => 0,
            _ => bail!("invalid CSV: extraneous character after quote"),
        };
    }
    ensure!(state != 2, "invalid CSV: missing closing quote");
    Ok(())
}

// Go LazyQuotes treats a non-closing quote inside a quoted field literally,
// including subsequent newlines. Escape those quotes for the CSV reader.
fn escape_lazy_quotes(data: &[u8], delimiter: u8) -> Vec<u8> {
    let mut output = Vec::with_capacity(data.len());
    let mut state = 0;
    let mut index = 0;
    while index < data.len() {
        let byte = data[index];
        match (state, byte) {
            (0, b'"') => state = 2,
            (0 | 1, b'\n') => state = 0,
            (0 | 1, b) if b == delimiter => state = 0,
            (0 | 1, _) => state = 1,
            (2, b'"') => match data.get(index + 1) {
                Some(b'"') => {
                    output.push(b'"');
                    index += 1;
                }
                None | Some(b'\n') => state = 1,
                Some(&b) if b == delimiter => state = 1,
                _ => output.push(b'"'),
            },
            _ => {}
        }
        output.push(byte);
        index += 1;
    }
    output
}

fn csv_reader(data: &[u8], delimiter: u8, strict: bool) -> Result<csv::Reader<Cursor<Vec<u8>>>> {
    let mut data = String::from_utf8_lossy(data)
        .replace("\r\n", "\n")
        .into_bytes();
    if data.last() == Some(&b'\r') {
        data.pop();
    }
    if strict {
        validate_quotes(&data)?;
    } else {
        data = escape_lazy_quotes(&data, delimiter);
    }
    Ok(csv::ReaderBuilder::new()
        .has_headers(false)
        .flexible(true)
        .delimiter(delimiter)
        .terminator(csv::Terminator::Any(b'\n'))
        .from_reader(Cursor::new(data)))
}

fn source_stops(data: &[u8]) -> Result<BTreeMap<String, Stop>> {
    let mut stops = BTreeMap::new();
    for (index, row) in csv_reader(data, b';', false)?.records().enumerate() {
        let row = row.context("parse stops source")?;
        let id = cell(&row, 0);
        if index == 0 || id.is_empty() {
            continue;
        }
        stops.insert(
            id.to_owned(),
            Stop {
                id: id.to_owned(),
                live_id: cell(&row, 1).to_owned(),
                name: cell(&row, 6).to_owned(),
                latitude: coordinate(cell(&row, 3)),
                longitude: coordinate(cell(&row, 4)),
                nearby_stop_ids: split_ids(cell(&row, 5)),
                modes: None,
                route_labels: None,
            },
        );
    }
    Ok(stops)
}

fn source_routes(data: &[u8]) -> Result<Vec<Route>> {
    let text = String::from_utf8_lossy(data);
    let mut result = Vec::new();
    let (mut last_label, mut last_mode, mut last_name) = ("", "", "");
    for (index, line) in text.split_terminator('\n').enumerate() {
        ensure!(line.len() < 65_536, "parse routes source: token too long");
        let line = line.trim_start_matches('\u{feff}').trim();
        let row: Vec<_> = line.split(';').collect();
        if index == 0 || row.len() < 15 {
            continue;
        }
        if !row[0].trim().is_empty() {
            last_label = row[0].trim();
        }
        if !row[3].trim().is_empty() {
            last_mode = row[3].trim();
        }
        if !row[10].trim().is_empty() {
            last_name = row[10].trim();
        }
        let stop_ids = split_ids(row[14]).or_else(|| split_ids(row[13]));
        if last_label.is_empty()
            || last_mode.is_empty()
            || last_name.is_empty()
            || stop_ids.is_none()
        {
            continue;
        }
        result.push(Route {
            label: last_label.to_owned(),
            mode: last_mode.to_owned(),
            name: last_name.to_owned(),
            stop_ids,
        });
    }
    Ok(result)
}

fn zip_file(
    archive: &rawzip::ZipSliceArchive<&[u8]>,
    entries: &[rawzip::ZipFileHeaderRecord<'_>],
    name: &str,
) -> Result<Option<Vec<u8>>> {
    let Some(entry) = entries
        .iter()
        .find(|entry| entry.file_path().as_bytes() == name.as_bytes())
    else {
        return Ok(None);
    };
    ensure!(!entry.flags().is_encrypted(), "encrypted gtfs {name}");
    let file = archive.get_entry(entry.wayfinder())?;
    let reader: Box<dyn Read> = match entry.compression_method() {
        rawzip::CompressionMethod::STORE => Box::new(file.data()),
        rawzip::CompressionMethod::DEFLATE => {
            Box::new(flate2::bufread::DeflateDecoder::new(file.data()))
        }
        _ => bail!("unsupported gtfs compression: {name}"),
    };
    let mut data = Vec::new();
    reader
        .take(entry.uncompressed_size_hint().saturating_add(1))
        .read_to_end(&mut data)
        .with_context(|| format!("read gtfs {name}"))?;
    ensure!(
        data.len() as u64 == entry.uncompressed_size_hint(),
        "invalid gtfs size: {name}"
    );
    let descriptor = file.data_descriptor()?;
    if let Some(descriptor) = descriptor {
        ensure!(
            descriptor.crc32() == entry.crc32(),
            "invalid gtfs descriptor: {name}"
        );
    }
    // Go permits an unset CRC only when there is no data descriptor.
    if descriptor.is_some() || entry.crc32() != 0 {
        ensure!(
            crc32fast::hash(&data) == entry.crc32(),
            "invalid gtfs checksum: {name}"
        );
    }
    Ok(Some(data))
}

struct Row<'a> {
    record: &'a csv::StringRecord,
    header: &'a BTreeMap<String, usize>,
}

impl Row<'_> {
    fn get(&self, name: &str) -> &str {
        self.header
            .get(name)
            .map(|&i| cell(self.record, i))
            .unwrap_or("")
    }
}

fn table(data: &[u8], mut visit: impl FnMut(Row<'_>)) -> Result<()> {
    let mut reader = csv_reader(data, b',', true)?;
    let mut record = csv::StringRecord::new();
    if !reader.read_record(&mut record)? {
        return Ok(());
    }
    let header: BTreeMap<_, _> = record
        .iter()
        .enumerate()
        .map(|(i, value)| (value.trim_start_matches('\u{feff}').trim().to_owned(), i))
        .collect();
    while reader.read_record(&mut record)? {
        visit(Row {
            record: &record,
            header: &header,
        });
    }
    Ok(())
}

type StopRoutes = BTreeMap<String, BTreeMap<String, Route>>;
type Gtfs = (
    BTreeMap<String, GtfsStop>,
    StopRoutes,
    BTreeMap<String, Route>,
);

fn gtfs(data: &[u8]) -> Result<Gtfs> {
    let (mut stops, mut stop_routes, mut routes) =
        (BTreeMap::new(), StopRoutes::new(), BTreeMap::new());
    if data.is_empty() {
        return Ok((stops, stop_routes, routes));
    }
    let archive = rawzip::ZipArchive::from_slice(data).context("open gtfs zip")?;
    let entries = archive
        .entries()
        .collect::<std::result::Result<Vec<_>, _>>()?;
    ensure!(
        entries.len() as u16 == archive.entries_hint() as u16,
        "invalid ZIP entry count"
    );
    if let Some(data) = zip_file(&archive, &entries, "stops.txt")? {
        table(&data, |row| {
            let id = row.get("stop_id");
            if !id.is_empty() {
                stops.insert(
                    id.to_owned(),
                    GtfsStop {
                        name: row.get("stop_name").to_owned(),
                        latitude: number(row.get("stop_lat")),
                        longitude: number(row.get("stop_lon")),
                    },
                );
            }
        })
        .context("parse gtfs stops")?;
    }
    if ["routes.txt", "trips.txt", "stop_times.txt"]
        .iter()
        .any(|name| {
            !entries
                .iter()
                .any(|entry| entry.file_path().as_bytes() == name.as_bytes())
        })
    {
        return Ok((stops, stop_routes, routes));
    }
    let (Some(route_data), Some(trip_data), Some(time_data)) = (
        zip_file(&archive, &entries, "routes.txt")?,
        zip_file(&archive, &entries, "trips.txt")?,
        zip_file(&archive, &entries, "stop_times.txt")?,
    ) else {
        return Ok((stops, stop_routes, routes));
    };
    let mut by_id = BTreeMap::new();
    table(&route_data, |row| {
        let id = row.get("route_id");
        if id.is_empty() {
            return;
        }
        let short = row.get("route_short_name");
        let long = row.get("route_long_name");
        let label = first(&[short, long, id]).to_owned();
        let name = first(&[long, &label]).to_owned();
        let mode = match row.get("route_type") {
            "0" | "900" => "tram",
            "3" => "bus",
            "11" | "800" => "trol",
            _ => "unknown",
        }
        .to_owned();
        by_id.insert(
            id.to_owned(),
            Route {
                label,
                mode,
                name,
                stop_ids: None,
            },
        );
    })
    .context("parse gtfs routes")?;
    let mut trips = HashMap::new();
    table(&trip_data, |row| {
        let id = row.get("trip_id");
        if !id.is_empty()
            && let Some(route) = by_id.get(row.get("route_id"))
        {
            trips.insert(id.to_owned(), route.clone());
        }
    })
    .context("parse gtfs trips")?;
    let mut route_stops: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    table(&time_data, |row| {
        let stop = row.get("stop_id");
        if stop.is_empty() {
            return;
        }
        if let Some(route) = trips.get(row.get("trip_id")) {
            let key = route.key();
            route_stops
                .entry(key.clone())
                .or_default()
                .insert(stop.to_owned());
            routes.entry(key.clone()).or_insert_with(|| route.clone());
            stop_routes
                .entry(stop.to_owned())
                .or_default()
                .entry(key)
                .or_insert_with(|| route.clone());
        }
    })
    .context("parse gtfs stop_times")?;
    for (key, ids) in route_stops {
        routes.get_mut(&key).unwrap().stop_ids = Some(ids.into_iter().collect());
    }
    Ok((stops, stop_routes, routes))
}

fn register(registry: &mut BTreeMap<String, Route>, route: Route) {
    let existing = registry.entry(route.key()).or_insert_with(|| route.clone());
    if existing.stop_ids.is_none() {
        existing.stop_ids = route.stop_ids;
    }
}

pub fn build(stops_raw: &[u8], routes_raw: &[u8], gtfs_raw: &[u8]) -> Result<Catalog> {
    let mut stops = source_stops(stops_raw)?;
    let source_routes = source_routes(routes_raw)?;
    let (gtfs_stops, gtfs_stop_routes, gtfs_routes) = gtfs(gtfs_raw)?;
    for stop in stops.values_mut() {
        if let Some(gtfs) = gtfs_stops.get(&stop.id) {
            if stop.name.trim().bytes().all(|c| c.is_ascii_digit()) {
                stop.name = first(&[&gtfs.name, &stop.name]).to_owned();
            }
            if stop.latitude == 0.0 {
                stop.latitude = gtfs.latitude;
            }
            if stop.longitude == 0.0 {
                stop.longitude = gtfs.longitude;
            }
        }
        if stop.name.trim().is_empty() {
            stop.name = format!("Stop {}", stop.id);
        }
    }
    for (id, gtfs) in &gtfs_stops {
        stops.entry(id.clone()).or_insert_with(|| Stop {
            id: id.clone(),
            live_id: String::new(),
            name: gtfs.name.clone(),
            latitude: gtfs.latitude,
            longitude: gtfs.longitude,
            modes: None,
            route_labels: None,
            nearby_stop_ids: None,
        });
    }
    let mut modes: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut labels: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    let mut registry = BTreeMap::new();
    for route in source_routes {
        for id in route.stop_ids.iter().flatten() {
            if stops.contains_key(id) {
                modes
                    .entry(id.clone())
                    .or_default()
                    .insert(route.mode.clone());
                labels
                    .entry(id.clone())
                    .or_default()
                    .insert(route.label.clone());
            }
        }
        register(&mut registry, route);
    }
    let candidates: Vec<_> = gtfs_stops
        .iter()
        .filter_map(|(id, stop)| {
            if stop.latitude == 0.0 || stop.longitude == 0.0 {
                return None;
            }
            gtfs_stop_routes.get(id).map(|routes| (stop, routes))
        })
        .collect();
    for (id, stop) in &stops {
        let mut matched = gtfs_stop_routes.get(id);
        if matched.is_none() && stop.latitude != 0.0 && stop.longitude != 0.0 {
            let mut distance = 120.0;
            for (gtfs, routes) in &candidates {
                let candidate = ((stop.latitude - gtfs.latitude) * 111_000.0).abs()
                    + ((stop.longitude - gtfs.longitude) * 64_000.0).abs();
                if candidate < distance {
                    distance = candidate;
                    matched = Some(*routes);
                }
            }
        }
        if let Some(routes) = matched {
            for route in routes.values() {
                modes
                    .entry(id.clone())
                    .or_default()
                    .insert(route.mode.clone());
                labels
                    .entry(id.clone())
                    .or_default()
                    .insert(route.label.clone());
            }
        }
    }
    for route in gtfs_routes.into_values() {
        register(&mut registry, route);
    }
    let mut stops: Vec<_> = stops.into_values().collect();
    for stop in &mut stops {
        ensure!(
            stop.latitude.is_finite() && stop.longitude.is_finite(),
            "non-finite stop coordinates"
        );
        stop.modes = modes.remove(&stop.id).map(|set| set.into_iter().collect());
        stop.route_labels = labels.remove(&stop.id).map(|set| set.into_iter().collect());
    }
    stops.sort_by(|a, b| (&a.name, &a.id).cmp(&(&b.name, &b.id)));
    let mut routes: Vec<_> = registry.into_values().collect();
    routes.sort_by(|a, b| (&a.mode, &a.label, &a.name).cmp(&(&b.mode, &b.label, &b.name)));
    Ok(Catalog {
        generated_at: Utc::now(),
        stops,
        routes,
    })
}
