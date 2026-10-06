//! Relay-only one-second usage aggregates and shared Riga calendar buckets.
use super::*;
use std::collections::BTreeSet;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(super) struct MemberActivityBucket {
    pub(super) day: String,
    pub(super) hour: usize,
    pub(super) expires_at: String,
}

pub(super) fn member_activity_bucket_with_retention(
    utc: DateTime<Utc>,
    retention_days: u64,
) -> Result<MemberActivityBucket, String> {
    let local = utc.with_timezone(&Riga);
    let day = local.date_naive();
    let expiry_day = day
        .checked_add_days(Days::new(retention_days))
        .ok_or_else(|| "activity expiry outside supported range".to_string())?;
    let expires_at = iso(Timestamp::from_micros_since_unix_epoch(
        riga_midnight(expiry_day)?.timestamp_micros(),
    ));
    Ok(MemberActivityBucket {
        day: format!("{:04}-{:02}-{:02}", day.year(), day.month(), day.day()),
        hour: local.hour() as usize,
        expires_at,
    })
}

fn riga_midnight(day: chrono::NaiveDate) -> Result<DateTime<Utc>, String> {
    let midnight = day
        .and_hms_opt(0, 0, 0)
        .ok_or_else(|| "activity expiry boundary unavailable".to_string())?;
    let local = match Riga.from_local_datetime(&midnight) {
        LocalResult::Single(value) => value,
        // Europe/Riga has no modern midnight transition, but choosing the
        // earliest occurrence keeps the boundary deterministic if that ever
        // changes in the timezone database.
        LocalResult::Ambiguous(earliest, _) => earliest,
        LocalResult::None => return Err("activity expiry boundary unavailable".into()),
    };
    Ok(local.with_timezone(&Utc))
}

pub(super) fn member_activity_row_id(ticket: &str, scope: &str, day: &str) -> String {
    format!(
        "{}:{}:{}",
        clean_ticket_id(ticket),
        scope.trim(),
        day.trim()
    )
}

fn streaming_bucket(timestamp: Timestamp, second: i64) -> Result<MemberActivityBucket, String> {
    let current = timestamp.to_micros_since_unix_epoch().div_euclid(1_000_000);
    if second < 0 || second > current || current - second > 2 {
        return Err("streaming_second_invalid".into());
    }
    let utc = DateTime::<Utc>2001:db8::1rom_timestamp(second, 0).ok_or("streaming_second_invalid")?;
    member_activity_bucket_with_retention(utc, MEMBER_ACTIVITY_RETENTION_DAYS)
}

fn apply_streaming_second(
    row: &mut TicketremoteMemberDailyActivity,
    bucket: &MemberActivityBucket,
    second: i64,
) -> bool {
    if row.lastStreamingSecond.is_some_and(|last| second <= last) {
        return false;
    }
    let hours = row
        .hourlyStreamingSeconds
        .get_or_insert_with(|| vec![0; 24]);
    hours.resize(24, 0);
    hours[bucket.hour] = hours[bucket.hour].saturating_add(1);
    row.lastStreamingSecond = Some(second);
    true
}

pub(super) fn record_streaming_second(
    ctx: &ReducerContext,
    ticket: &str,
    second: i64,
    emails: Vec<String>,
) -> Result<(), String> {
    let bucket = streaming_bucket(ctx.timestamp, second)?;
    let ticket = clean_ticket_id(ticket);
    action_statistics::ensure_tracking(ctx, &ticket);
    let tracking = ctx.db.ticketremote_action_statistics_tracking();
    let mut start = tracking.id().find(&ticket).ok_or("tracking_unavailable")?;
    if start.streamingStartedAt.is_none() {
        start.streamingStartedAt = Some(now(ctx));
        tracking.id().update(start);
    }
    let table = ctx.db.ticketremote_member_daily_activity();
    for email in emails
        .into_iter()
        .map(|email| clean_email(&email))
        .collect::<BTreeSet<_>>()
    {
        if email.is_empty()
            || !(is_member(ctx, &ticket, &email)
                || super::invitations::is_guest_actor(ctx, &ticket, &email))
        {
            continue;
        }
        let scope = account_scope_id(&email);
        let id = member_activity_row_id(&ticket, &scope, &bucket.day);
        let existing = table.id().find(&id);
        let update = existing.is_some();
        let mut row = existing.unwrap_or_else(|| TicketremoteMemberDailyActivity {
            id,
            ticketId: ticket.clone(),
            accountScopeId: scope,
            day: bucket.day.clone(),
            hourlyTicks: vec![0; 24],
            lastTickSlot: i64::MIN,
            firstTickAt: String::new(),
            lastTickAt: String::new(),
            updatedAt: now(ctx),
            expiresAt: bucket.expires_at.clone(),
            coverageFloorSlot: None,
            slotCoverage: None,
            hourlyStreamingSeconds: None,
            lastStreamingSecond: None,
        });
        if apply_streaming_second(&mut row, &bucket, second) {
            row.updatedAt = now(ctx);
            if update {
                table.id().update(row);
            } else {
                table.insert(row);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn seconds_validate_time_and_bucket_riga_midnight_and_dst() {
        for (time, day, hour) in [
            ("2026-09-11T20:59:59Z", "2026-09-11", 23),
            ("2026-09-11T21:00:00Z", "2026-09-12", 0),
            ("2026-10-25T00:30:00Z", "2026-10-25", 3),
            ("2026-10-25T01:30:00Z", "2026-10-25", 3),
        ] {
            let utc = time.parse::<DateTime<Utc>>().unwrap();
            let now = Timestamp::from_micros_since_unix_epoch(utc.timestamp_micros());
            let second = utc.timestamp();
            let bucket = streaming_bucket(now, second).unwrap();
            assert_eq!((bucket.day.as_str(), bucket.hour), (day, hour));
            assert!(streaming_bucket(now, second - 2).is_ok());
            assert!(streaming_bucket(now, second - 3).is_err());
            assert!(streaming_bucket(now, second + 1).is_err());
        }
    }
    #[test]
    fn seconds_deduplicate_without_changing_historical_viewing() {
        let utc = "2026-09-11T10:00:00Z".parse::<DateTime<Utc>>().unwrap();
        let second = utc.timestamp();
        let bucket = streaming_bucket(
            Timestamp::from_micros_since_unix_epoch(utc.timestamp_micros()),
            second,
        )
        .unwrap();
        let mut row = TicketremoteMemberDailyActivity {
            id: "test".into(),
            ticketId: "test".into(),
            accountScopeId: "test".into(),
            day: bucket.day.clone(),
            hourlyTicks: vec![7; 24],
            lastTickSlot: 123,
            firstTickAt: "before".into(),
            lastTickAt: "after".into(),
            updatedAt: String::new(),
            expiresAt: bucket.expires_at.clone(),
            coverageFloorSlot: None,
            slotCoverage: None,
            hourlyStreamingSeconds: None,
            lastStreamingSecond: None,
        };
        assert!(apply_streaming_second(&mut row, &bucket, second));
        assert!(!apply_streaming_second(&mut row, &bucket, second));
        assert!(!apply_streaming_second(&mut row, &bucket, second - 1));
        assert!(apply_streaming_second(&mut row, &bucket, second + 1));
        assert_eq!(row.hourlyStreamingSeconds.unwrap().iter().sum::<u32>(), 2);
        assert_eq!(row.hourlyTicks, vec![7; 24]);
        assert_eq!(
            (
                row.lastTickSlot,
                row.firstTickAt.as_str(),
                row.lastTickAt.as_str()
            ),
            (123, "before", "after")
        );
    }
}
