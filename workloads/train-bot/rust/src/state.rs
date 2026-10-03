use crate::{
    Result,
    db_types::*,
    domain::{self, CheckIn, FavoriteRoute, RouteCheckIn, UserSettings},
    spacetime::Database,
    time::Time,
};
use chrono::Duration;
use serde::de::DeserializeOwned;
use serde_json::{Value, json};
use std::{collections::HashSet, sync::Arc};
use telegramweb::signing::go_json;

pub struct State {
    pub db: Arc<Database>,
    pub zone: chrono_tz::Tz,
}
impl State {
    pub async fn rider(&self, user: i64) -> Result<Option<Rider>> {
        field(
            self.db
                .procedure("service_get_rider", json!([stable_id(user)]))
                .await?,
            "rider",
        )
    }
    pub async fn ensure_rider(&self, user: i64) -> Result<Rider> {
        if let Some(rider) = self.rider(user).await? {
            return Ok(rider);
        }
        let now = Time::now().seconds();
        let rider = Rider {
            stable_id: stable_id(user),
            telegram_user_id: user.to_string(),
            nickname: domain::nickname(user),
            created_at: now.clone(),
            updated_at: now.clone(),
            last_seen_at: now.clone(),
            settings: SettingsRow {
                alerts_enabled: true,
                alert_style: "DETAILED".into(),
                language: "LV".into(),
                updated_at: now,
            },
            favorites: Some(vec![]),
            mutes: Some(vec![]),
            subscriptions: Some(vec![]),
            ..Default::default()
        };
        self.put_rider(&rider).await?;
        Ok(rider)
    }
    pub async fn put_rider(&self, rider: &Rider) -> Result<()> {
        self.db
            .reducer(
                "service_put_rider",
                json!([go_json(&serde_json::to_value(rider)?)?]),
            )
            .await?;
        Ok(())
    }
    pub async fn settings(&self, user: i64) -> Result<UserSettings> {
        let rider = self.ensure_rider(user).await?;
        Ok(UserSettings {
            user_id: user,
            alerts_enabled: rider.settings.alerts_enabled,
            alert_style: style(&rider.settings.alert_style),
            language: language(&rider.settings.language),
            updated_at: rider.settings.updated_at.trim().parse().unwrap_or_default(),
        })
    }
    pub async fn has_settings(&self, user: i64) -> Result<bool> {
        Ok(self.rider(user).await?.is_some())
    }
    pub async fn set_alerts(&self, user: i64, enabled: bool) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        rider.settings.alerts_enabled = enabled;
        touch_settings(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn set_style(&self, user: i64, style: &str) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        rider.settings.alert_style = style.into();
        touch_settings(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn set_language(&self, user: i64, language: &str) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        rider.settings.language = language.into();
        touch_settings(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn toggle_style(&self, user: i64) -> Result<String> {
        let settings = self.settings(user).await?;
        let next = if settings.alert_style == "DETAILED" {
            "DISCREET"
        } else {
            "DETAILED"
        };
        self.set_style(user, next).await?;
        Ok(next.into())
    }
    pub async fn reset_test_user(&self, user: i64) -> Result<()> {
        self.db
            .reducer("service_reset_test_rider", json!([stable_id(user)]))
            .await?;
        Ok(())
    }
    pub async fn consume_test_ticket(&self, nonce: &str, user: i64, expires: Time) -> Result<bool> {
        match self
            .db
            .reducer(
                "service_consume_test_login_ticket",
                json!([nonce.trim(), stable_id(user), expires.seconds()]),
            )
            .await
        {
            Ok(_) => Ok(true),
            Err(error)
                if error
                    .to_string()
                    .to_lowercase()
                    .contains("test login ticket already used") =>
            {
                Ok(false)
            }
            Err(error) => Err(error),
        }
    }
    pub async fn check_in(
        &self,
        user: i64,
        train: &str,
        boarding: Option<&str>,
        at: Time,
        until: Time,
    ) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        rider.current_ride = Some(RideRow {
            train_instance_id: train.trim().into(),
            boarding_station_id: boarding.unwrap_or("").trim().into(),
            checked_in_at: at.seconds(),
            auto_checkout_at: until.seconds(),
        });
        rider.undo_ride = None;
        touch(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn active_check_in(&self, user: i64, now: Time) -> Result<Option<CheckIn>> {
        let Some(ride) = self.rider(user).await?.and_then(|rider| rider.current_ride) else {
            return Ok(None);
        };
        let until: Time = ride.auto_checkout_at.parse()?;
        if until < now {
            return Ok(None);
        }
        Ok(Some(CheckIn {
            user_id: user,
            train_instance_id: ride.train_instance_id,
            boarding_station_id: nonempty(&ride.boarding_station_id),
            checked_in_at: ride.checked_in_at.parse()?,
            auto_checkout_at: until,
            is_active: true,
            ..Default::default()
        }))
    }
    pub async fn checkout(&self, user: i64) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        rider.current_ride = None;
        touch(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn set_mute(&self, user: i64, train: &str, until: Time) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        let mutes = rider.mutes.get_or_insert_default();
        mutes.retain(|v| v.train_instance_id.trim() != train.trim());
        mutes.insert(
            0,
            MuteRow {
                train_instance_id: train.trim().into(),
                muted_until: until.seconds(),
                created_at: Time::now().seconds(),
            },
        );
        touch(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn is_muted(&self, user: i64, train: &str, now: Time) -> Result<bool> {
        let Some(rider) = self.rider(user).await? else {
            return Ok(false);
        };
        Ok(rider.mutes.unwrap_or_default().iter().any(|mute| {
            mute.train_instance_id.trim() == train.trim()
                && mute
                    .muted_until
                    .parse::<Time>()
                    .is_ok_and(|until| until >= now)
        }))
    }
    pub async fn active_check_in_users(&self, train: &str, now: Time) -> Result<Vec<i64>> {
        self.active_users("service_list_active_checkin_users", train, now)
            .await
    }
    pub async fn active_subscription_users(&self, train: &str, now: Time) -> Result<Vec<i64>> {
        self.active_users("service_list_active_subscription_users", train, now)
            .await
    }
    async fn active_users(&self, procedure: &str, train: &str, now: Time) -> Result<Vec<i64>> {
        let rows: Vec<String> = field(
            self.db
                .procedure(procedure, json!([train.trim(), now.seconds()]))
                .await?,
            "userIds",
        )?;
        let mut rows = clean_strings(&rows);
        rows.sort();
        Ok(rows
            .into_iter()
            .filter_map(|v| v.trim().parse::<i64>().ok())
            .filter(|v| *v > 0)
            .collect())
    }
    pub async fn set_route_check_in(
        &self,
        user: i64,
        id: &str,
        name: &str,
        stations: &[String],
        at: Time,
        expires: Time,
    ) -> Result<()> {
        let rider = self.ensure_rider(user).await?;
        self.db
            .reducer(
                "service_upsert_route_checkin",
                json!([
                    rider.stable_id.trim(),
                    id.trim(),
                    name.trim(),
                    go_json(&json!(clean_strings(stations)))?,
                    at.seconds(),
                    expires.seconds()
                ]),
            )
            .await?;
        Ok(())
    }
    pub async fn route_check_in(&self, user: i64, now: Time) -> Result<Option<RouteCheckIn>> {
        let row: Option<RouteCheckInRow> = field(
            self.db
                .procedure(
                    "service_get_route_checkin",
                    json!([stable_id(user), now.seconds()]),
                )
                .await?,
            "routeCheckIn",
        )?;
        row.map(route_domain)
            .transpose()
            .map(|row| row.filter(|r| r.is_active && r.expires_at >= now))
    }
    pub async fn route_checkout(&self, user: i64) -> Result<()> {
        self.db
            .reducer("service_checkout_route_checkin", json!([stable_id(user)]))
            .await?;
        Ok(())
    }
    pub async fn route_check_ins(&self, now: Time) -> Result<Vec<RouteCheckIn>> {
        let rows: Vec<RouteCheckInRow> = field(
            self.db
                .procedure("service_list_active_route_checkins", json!([now.seconds()]))
                .await?,
            "routeCheckIns",
        )?;
        let mut result = Vec::new();
        for row in rows {
            let row = route_domain(row)?;
            if row.is_active && row.expires_at >= now {
                result.push(row);
            }
        }
        result.sort_by_key(|v| v.user_id);
        Ok(result)
    }
    pub async fn subscribe(&self, user: i64, train: &str, expires: Time) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        let now = Time::now().seconds();
        let subscriptions = rider.subscriptions.get_or_insert_default();
        subscriptions.retain(|s| s.train_instance_id.trim() != train.trim());
        subscriptions.insert(
            0,
            SubscriptionRow {
                train_instance_id: train.trim().into(),
                expires_at: expires.seconds(),
                is_active: true,
                created_at: now.clone(),
                updated_at: now.clone(),
            },
        );
        rider.updated_at = now.clone();
        rider.last_seen_at = now;
        self.put_rider(&rider).await
    }
    pub async fn unsubscribe(&self, user: i64, train: &str) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        for item in rider.subscriptions.iter_mut().flatten() {
            if item.train_instance_id.trim() == train.trim() {
                item.is_active = false;
                item.updated_at = Time::now().seconds();
            }
        }
        touch(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn subscribed(&self, user: i64, train: &str, now: Time) -> Result<bool> {
        let Some(rider) = self.rider(user).await? else {
            return Ok(false);
        };
        Ok(rider.subscriptions.unwrap_or_default().iter().any(|v| {
            v.train_instance_id.trim() == train.trim()
                && v.is_active
                && v.expires_at
                    .parse::<Time>()
                    .is_ok_and(|expires| expires >= now)
        }))
    }
    pub async fn put_favorite(&self, user: i64, from: &str, to: &str) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        let from = from.trim();
        let to = to.trim();
        let favorites = rider.favorites.get_or_insert_default();
        favorites.retain(|v| v.from_station_id.trim() != from || v.to_station_id.trim() != to);
        favorites.insert(
            0,
            FavoriteRow {
                from_station_id: from.into(),
                to_station_id: to.into(),
                from_station_name: self.station_name(from).await,
                to_station_name: self.station_name(to).await,
                created_at: Time::now().seconds(),
            },
        );
        touch(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn delete_favorite(&self, user: i64, from: &str, to: &str) -> Result<()> {
        let mut rider = self.ensure_rider(user).await?;
        rider.favorites.get_or_insert_default().retain(|v| {
            v.from_station_id.trim() != from.trim() || v.to_station_id.trim() != to.trim()
        });
        touch(&mut rider);
        self.put_rider(&rider).await
    }
    pub async fn favorites(&self, user: i64) -> Result<Vec<FavoriteRoute>> {
        let Some(rider) = self.rider(user).await? else {
            return Ok(vec![]);
        };
        let mut rows = rider
            .favorites
            .unwrap_or_default()
            .into_iter()
            .map(|row| favorite_domain(user, row))
            .collect::<Result<Vec<_>>>()?;
        sort_favorites(&mut rows);
        Ok(rows)
    }
    pub async fn all_favorites(&self) -> Result<Vec<FavoriteRoute>> {
        let riders: Vec<Rider> = field(
            self.db.procedure("service_list_riders", json!([])).await?,
            "riders",
        )?;
        let mut result = Vec::new();
        for rider in riders {
            if let Some(user) = telegram_user(&rider.stable_id) {
                for row in rider.favorites.unwrap_or_default() {
                    result.push(favorite_domain(user, row)?);
                }
            }
        }
        sort_favorites(&mut result);
        Ok(result)
    }
    pub async fn station_name(&self, id: &str) -> String {
        let now = Time::now().utc();
        for at in [now, now - Duration::hours(24)] {
            let date = at.format("%Y-%m-%d").to_string();
            let result = self
                .db
                .procedure("service_get_schedule", json!([date]))
                .await
                .and_then(|value| field::<Option<ServiceDay>>(value, "serviceDay"));
            match result {
                Err(_) => return String::new(),
                Ok(Some(day)) => {
                    for station in day.stations.unwrap_or_default() {
                        if station.id.trim() == id.trim() {
                            return station.name.trim().into();
                        }
                    }
                }
                Ok(None) => {}
            }
        }
        String::new()
    }
}

pub fn field<T: DeserializeOwned + Default>(payload: Value, key: &str) -> Result<T> {
    if !payload.is_null() && !payload.is_object() {
        return Err("decode procedure payload: expected object".into());
    }
    match payload.get(key) {
        Some(value) if !value.is_null() => Ok(serde_json::from_value(value.clone())?),
        _ => Ok(T::default()),
    }
}
pub fn stable_id(user: i64) -> String {
    format!("telegram:{user}")
}
pub fn telegram_user(stable: &str) -> Option<i64> {
    stable.trim().strip_prefix("telegram:")?.parse().ok()
}
pub fn clean_strings(items: &[String]) -> Vec<String> {
    let mut seen = HashSet::new();
    items
        .iter()
        .map(|v| v.trim())
        .filter(|v| !v.is_empty() && seen.insert(*v))
        .map(str::to_string)
        .collect()
}
pub fn style(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("DISCREET") {
        "DISCREET"
    } else {
        "DETAILED"
    }
    .into()
}
pub fn language(raw: &str) -> String {
    if raw.trim().eq_ignore_ascii_case("EN") {
        "EN"
    } else {
        "LV"
    }
    .into()
}
fn nonempty(raw: &str) -> Option<String> {
    if raw.trim().is_empty() {
        None
    } else {
        Some(raw.trim().into())
    }
}
fn touch(rider: &mut Rider) {
    rider.updated_at = Time::now().seconds();
    rider.last_seen_at = rider.updated_at.clone();
}
fn touch_settings(rider: &mut Rider) {
    touch(rider);
    rider.settings.updated_at = rider.updated_at.clone();
}
fn route_domain(row: RouteCheckInRow) -> Result<RouteCheckIn> {
    Ok(RouteCheckIn {
        user_id: row.user_id.trim().parse()?,
        route_id: row.route_id.trim().into(),
        route_name: row.route_name.trim().into(),
        station_ids: clean_strings(&row.station_ids.unwrap_or_default()),
        checked_in_at: row.checked_in_at.trim().parse()?,
        expires_at: row.expires_at.trim().parse()?,
        is_active: true,
        ..Default::default()
    })
}
fn favorite_domain(user: i64, row: FavoriteRow) -> Result<FavoriteRoute> {
    Ok(FavoriteRoute {
        user_id: user,
        from_station_id: row.from_station_id.trim().into(),
        from_station_name: row.from_station_name.trim().into(),
        to_station_id: row.to_station_id.trim().into(),
        to_station_name: row.to_station_name.trim().into(),
        created_at: row.created_at.trim().parse()?,
    })
}
fn sort_favorites(rows: &mut [FavoriteRoute]) {
    rows.sort_by(|a, b| {
        b.created_at
            .cmp(&a.created_at)
            .then(a.user_id.cmp(&b.user_id))
            .then(a.from_station_id.cmp(&b.from_station_id))
            .then(a.to_station_id.cmp(&b.to_station_id))
    });
}
