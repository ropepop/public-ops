//! The public identity and redaction rules shared by reports and incident reads.
use crate::{Result, model::*, time::Time};
use chrono::Timelike;

pub fn lower(value: &str) -> String {
    value
        .chars()
        .map(|c| c.to_lowercase().next().unwrap_or(c))
        .collect()
}
pub fn sanitize_key(value: &str) -> String {
    let clean = lower(value.trim());
    if clean.is_empty() {
        return "unknown".into();
    }
    let mut output = String::new();
    for c in clean.chars() {
        let c = if matches!(c, ' ' | '/' | '\\' | ':' | '|' | '>' | '<') {
            '-'
        } else {
            c
        };
        if c != '-' || !output.ends_with('-') {
            output.push(c);
        }
    }
    let clean = output.trim_matches('-');
    if clean.is_empty() {
        "unknown".into()
    } else {
        clean.into()
    }
}
pub fn public_id(prefix: &str, value: &str) -> String {
    let clean = if value.trim().is_empty() {
        "unknown"
    } else {
        value.trim()
    };
    let hash = clean.encode_utf16().fold(2166136261u32, |hash, unit| {
        (hash ^ unit as u32).wrapping_mul(16777619)
    });
    format!("{}-{hash:08x}", prefix.trim())
}
pub fn hashed(value: &str, prefix: &str) -> bool {
    let clean = lower(value.trim());
    let prefix = format!("{}-", lower(prefix.trim()));
    clean
        .strip_prefix(&prefix)
        .is_some_and(|suffix| suffix.len() == 8 && suffix.bytes().all(|b| b.is_ascii_hexdigit()))
}
pub fn opaque_area(value: &str) -> bool {
    hashed(&format!("area:{}", value.trim()), "area:pub")
}
pub fn opaque_vehicle(value: &str) -> bool {
    hashed(&format!("vehicle:{}", value.trim()), "vehicle:pub")
}
pub fn area_id(scope: &str) -> String {
    if opaque_area(scope) {
        format!("area:{}", lower(scope.trim()))
    } else {
        public_id("area:pub", scope)
    }
}
pub fn vehicle_id(scope: &str) -> String {
    if opaque_vehicle(scope) {
        format!("vehicle:{}", lower(scope.trim()))
    } else {
        public_id("vehicle:pub", scope)
    }
}
pub fn stop_id(stop: &str) -> String {
    format!("stop:{}", sanitize_key(stop))
}
pub fn vehicle_scope(input: &VehicleReportInput) -> String {
    if !input.public_vehicle_id.is_empty() {
        return format!("public:{}", input.public_vehicle_id);
    }
    let mode = lower(input.mode.trim());
    let route = input.route_label.trim();
    let direction = input.direction.trim();
    if !input.live_row_id.trim().is_empty() {
        format!(
            "live:{mode}:{route}:{direction}:{}",
            input.live_row_id.trim()
        )
    } else {
        format!(
            "fallback:{mode}:{route}:{direction}:{}",
            lower(input.destination.trim())
        )
    }
}
pub fn existing_vehicle_scope(item: &VehicleSighting) -> String {
    let scope = item.scope_key.trim();
    if !scope.is_empty() && !opaque_vehicle(scope) {
        return scope.into();
    }
    vehicle_scope(&VehicleReportInput {
        public_vehicle_id: item.public_vehicle_id.clone(),
        mode: item.mode.clone(),
        route_label: item.route_label.clone(),
        direction: item.direction.clone(),
        destination: item.destination.clone(),
        live_row_id: item.live_row_id.clone(),
        ..Default::default()
    })
}
pub fn vehicle_report_location(
    input: &VehicleReportInput,
    now: Time,
) -> Result<Option<ReportLocation>> {
    if !input.public_vehicle_id.is_empty()
        && !crate::live::is_public_vehicle_id(&input.public_vehicle_id)
    {
        return Err("invalid public vehicle id".into());
    }
    match (input.latitude, input.longitude) {
        (None, None) => Ok(None),
        (Some(latitude), Some(longitude))
            if coordinate(latitude, -90.0, 90.0) && coordinate(longitude, -180.0, 180.0) =>
        {
            Ok(Some(ReportLocation {
                latitude: (latitude * 1000.0).round() / 1000.0,
                longitude: (longitude * 1000.0).round() / 1000.0,
                reported_at: public_time(now),
            }))
        }
        _ => Err("invalid vehicle report coordinates".into()),
    }
}
pub fn normalize_area(input: &AreaReportInput) -> Result<AreaReportInput> {
    let description = input
        .description
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    if description.is_empty() {
        return Err("description is required".into());
    }
    if description.chars().count() > 160 {
        return Err("description is too long".into());
    }
    if !coordinate(input.latitude, -90.0, 90.0) || !coordinate(input.longitude, -180.0, 180.0) {
        return Err("invalid coordinates".into());
    }
    Ok(AreaReportInput {
        latitude: (input.latitude * 100000.0).round() / 100000.0,
        longitude: (input.longitude * 100000.0).round() / 100000.0,
        radius_meters: radius(input.radius_meters),
        description,
    })
}
fn coordinate(value: f64, min: f64, max: f64) -> bool {
    value.is_finite() && value >= min && value <= max
}
fn radius(value: i64) -> i64 {
    if value <= 0 { 100 } else { value.min(500) }
}
fn public_radius(value: i64) -> i64 {
    radius(value).max(250)
}
pub fn area_scope(input: &AreaReportInput) -> String {
    let normalized = normalize_area(input).unwrap_or_else(|_| input.clone());
    let slug = sanitize_key(&normalized.description)
        .chars()
        .take(48)
        .collect::<String>();
    let slug = slug.trim_matches('-');
    let slug = if slug.is_empty() { "area" } else { slug };
    format!(
        "{}:{}:{}:{slug}",
        go_int((normalized.latitude * 1000.0).round()),
        go_int((normalized.longitude * 1000.0).round()),
        radius(normalized.radius_meters)
    )
}
fn go_int(value: f64) -> i64 {
    if !(-9223372036854775808.0..9223372036854775808.0).contains(&value) {
        i64::MIN
    } else {
        value as i64
    }
}
pub fn existing_area_scope(item: &AreaReport) -> String {
    if !item.scope_key.trim().is_empty() {
        item.scope_key.trim().into()
    } else {
        area_scope(&area_input(item))
    }
}
pub fn area_input(item: &AreaReport) -> AreaReportInput {
    AreaReportInput {
        latitude: item.latitude,
        longitude: item.longitude,
        radius_meters: item.radius_meters,
        description: item.description.clone(),
    }
}
pub fn public_time(value: Time) -> Time {
    if value.is_zero() {
        value
    } else {
        Time(value.utc().0.with_nanosecond(0).unwrap())
    }
}
fn report_id(value: &str, prefix: &str) -> String {
    if hashed(value, prefix) {
        lower(value.trim())
    } else {
        public_id(prefix, value)
    }
}
pub fn public_area_id(
    current: &str,
    scope: &str,
    latitude: f64,
    longitude: f64,
    radius_meters: i64,
    description: &str,
) -> String {
    let current = lower(current.trim());
    let scope = lower(scope.trim());
    if hashed(&current, "area:pub") {
        return current;
    }
    if opaque_area(&scope) {
        return area_id(&scope);
    }
    if coordinate(latitude, -90.0, 90.0) && coordinate(longitude, -180.0, 180.0) {
        return area_id(&area_scope(&AreaReportInput {
            latitude,
            longitude,
            radius_meters,
            description: description.into(),
        }));
    }
    if !scope.is_empty() {
        return area_id(&scope);
    }
    public_id("area:pub", &current)
}
fn public_vehicle_id(current: &str, vehicle: Option<&IncidentVehicleContext>) -> String {
    let current = lower(current.trim());
    if hashed(&current, "vehicle:pub") {
        return current;
    }
    if let Some(item) = vehicle {
        if !item.scope_key.trim().is_empty() {
            return vehicle_id(&item.scope_key);
        }
        return vehicle_id(&vehicle_scope(&VehicleReportInput {
            public_vehicle_id: item.public_vehicle_id.clone(),
            mode: item.mode.clone(),
            route_label: item.route_label.clone(),
            direction: item.direction.clone(),
            destination: item.destination.clone(),
            live_row_id: item.live_row_id.clone(),
            ..Default::default()
        }));
    }
    public_id("vehicle:pub", &current)
}
pub fn redact_summary(mut item: IncidentSummary) -> IncidentSummary {
    item.last_reporter = "anonīmi".into();
    item.last_report_at = public_time(item.last_report_at);
    item.sighting_location = item.sighting_location.and_then(|location| {
        vehicle_report_location(
            &VehicleReportInput {
                latitude: Some(location.latitude),
                longitude: Some(location.longitude),
                ..Default::default()
            },
            location.reported_at,
        )
        .ok()
        .flatten()
    });
    if item.scope.trim().eq_ignore_ascii_case("area") {
        item.scope = "area".into();
        item.subject_id.clear();
        item.id = match item.area.as_ref() {
            Some(area) => public_area_id(
                &item.id,
                &area.scope_key,
                area.latitude,
                area.longitude,
                area.radius_meters,
                &area.description,
            ),
            None => public_area_id(&item.id, "", 2001:db8::1NAN, 2001:db8::1NAN, 0, ""),
        };
        if let Some(area) = item.area.as_mut() {
            area.scope_key.clear();
            area.latitude = (area.latitude * 1000.0).round() / 1000.0;
            area.longitude = (area.longitude * 1000.0).round() / 1000.0;
            area.radius_meters = public_radius(area.radius_meters);
        }
    }
    if item.scope == "vehicle" {
        item.id = public_vehicle_id(&item.id, item.vehicle.as_ref());
        if !hashed(&item.subject_id, "vehicle:pub") {
            item.subject_id.clear();
        }
        if let Some(vehicle) = item.vehicle.as_mut() {
            if !hashed(&vehicle.public_vehicle_id, "vehicle:pub") {
                vehicle.public_vehicle_id = item.subject_id.clone();
            }
            vehicle.scope_key.clear();
            vehicle.live_row_id.clear();
        }
    }
    item
}
pub fn redact_comment(mut item: IncidentComment) -> IncidentComment {
    item.id = if hashed(&item.id, "incident-comment:pub") {
        lower(item.id.trim())
    } else {
        let at = public_time(item.created_at);
        public_id(
            "incident-comment:pub",
            &format!(
                "{}|{}|{}",
                item.incident_id.trim(),
                item.id.trim(),
                if at.is_zero() {
                    String::new()
                } else {
                    at.seconds()
                }
            ),
        )
    };
    item.nickname = "anonīmi".into();
    item.created_at = public_time(item.created_at);
    item
}
pub fn redact_detail(mut item: IncidentDetail) -> IncidentDetail {
    item.summary = redact_summary(item.summary);
    for event in &mut item.events {
        event.id.clear();
        event.kind.clear();
        event.nickname = "anonīmi".into();
        event.created_at = public_time(event.created_at);
    }
    item.comments = item
        .comments
        .into_iter()
        .map(|mut c| {
            if item.summary.scope == "area" || item.summary.scope == "vehicle" {
                c.incident_id = item.summary.id.clone();
            }
            redact_comment(c)
        })
        .collect();
    item
}
pub fn redact_area(mut item: PublicAreaReport) -> PublicAreaReport {
    item.id = report_id(&item.id, "area-report:pub");
    item.incident_id = public_area_id(
        &item.incident_id,
        "",
        item.latitude,
        item.longitude,
        item.radius_meters,
        &item.description,
    );
    item.latitude = (item.latitude * 1000.0).round() / 1000.0;
    item.longitude = (item.longitude * 1000.0).round() / 1000.0;
    item.radius_meters = public_radius(item.radius_meters);
    item.created_at = public_time(item.created_at);
    item
}
pub fn public_area(item: &AreaReport) -> PublicAreaReport {
    redact_area(PublicAreaReport {
        id: report_id(&item.id, "area-report:pub"),
        incident_id: public_area_id(
            "",
            &item.scope_key,
            item.latitude,
            item.longitude,
            item.radius_meters,
            &item.description,
        ),
        latitude: item.latitude,
        longitude: item.longitude,
        radius_meters: item.radius_meters,
        description: item.description.clone(),
        created_at: item.created_at,
    })
}
pub fn redact_sightings(mut item: VisibleSightings) -> VisibleSightings {
    for stop in item.stop_sightings.iter_mut().flatten() {
        stop.id = report_id(&stop.id, "stop-report:pub");
        stop.created_at = public_time(stop.created_at);
    }
    for vehicle in item.vehicle_sightings.iter_mut().flatten() {
        vehicle.id = report_id(&vehicle.id, "vehicle-report:pub");
        vehicle.live_row_id.clear();
        vehicle.created_at = public_time(vehicle.created_at);
    }
    item.area_reports = item
        .area_reports
        .map(|items| items.into_iter().map(redact_area).collect());
    item
}
pub fn user_sightings(
    catalog: &Catalog,
    stops: Vec<StopSighting>,
    vehicles: Vec<VehicleSighting>,
    areas: Vec<AreaReport>,
    user: i64,
    stop_id: &str,
    limit: i64,
) -> VisibleSightings {
    let names = crate::model::stop_names(catalog);
    let mut item = VisibleSightings {
        stop_sightings: Some(
            stops
                .into_iter()
                .filter(|s| s.user_id == user)
                .map(|s| PublicStopSighting {
                    id: report_id(&s.id, "stop-report:pub"),
                    stop_name: names.get(&s.stop_id).cloned().unwrap_or_default(),
                    stop_id: s.stop_id,
                    created_at: public_time(s.created_at),
                })
                .collect(),
        ),
        vehicle_sightings: Some(
            vehicles
                .into_iter()
                .filter(|s| s.user_id == user)
                .map(|s| PublicVehicleSighting {
                    public_vehicle_id: s.public_vehicle_id.clone(),
                    id: report_id(&s.id, "vehicle-report:pub"),
                    stop_name: names.get(&s.stop_id).cloned().unwrap_or_default(),
                    stop_id: s.stop_id,
                    mode: s.mode,
                    route_label: s.route_label,
                    direction: s.direction,
                    destination: s.destination,
                    departure_seconds: s.departure_seconds,
                    live_row_id: String::new(),
                    created_at: public_time(s.created_at),
                })
                .collect(),
        ),
        area_reports: Some(
            areas
                .iter()
                .filter(|a| a.user_id == user && stop_id.trim().is_empty())
                .map(public_area)
                .collect(),
        ),
    };
    if limit > 0 {
        if let Some(items) = item.stop_sightings.as_mut() {
            items.truncate(limit as usize);
        }
        if let Some(items) = item.vehicle_sightings.as_mut() {
            items.truncate(limit as usize);
        }
        if let Some(items) = item.area_reports.as_mut() {
            items.truncate(limit as usize);
        }
    }
    item
}
