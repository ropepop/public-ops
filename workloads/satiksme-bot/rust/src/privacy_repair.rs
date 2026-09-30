//! Idempotent startup repair of retained incident identities, before writers start.
use crate::{
    Result,
    model::*,
    privacy::*,
    reports::{Reports, epoch},
    time::Time,
};
use std::collections::{BTreeMap, HashMap};

impl Reports {
    pub async fn repair_vehicle_privacy(&self, since: Time) -> Result<usize> {
        let since = if since.is_zero() {
            epoch()
        } else {
            since.utc()
        };
        let items = self
            .db
            .list_vehicles(since, "", 0)
            .await
            .map_err(|e| format!("list vehicle sightings for privacy repair: {e}"))?;
        let mut logical_by_public = HashMap::new();
        let mut groups: BTreeMap<String, (String, String, usize)> = BTreeMap::new();
        for item in items {
            let logical = existing_vehicle_scope(&item);
            let public = vehicle_id(&logical);
            if logical_by_public
                .insert(public.clone(), logical.clone())
                .is_some_and(|old| old != logical)
            {
                return Err(
                    "opaque vehicle incident collision requires manual privacy repair".into(),
                );
            }
            let stored = item.scope_key.trim();
            if opaque_vehicle(stored) {
                if lower(stored) != public.trim_start_matches("vehicle:") {
                    return Err("opaque vehicle scope does not match its sighting".into());
                }
                continue;
            }
            let stored = if stored.is_empty() { &logical } else { stored };
            let legacy = format!("vehicle:{}", sanitize_key(stored));
            let group = groups
                .entry(legacy)
                .or_insert_with(|| (public.clone(), logical.clone(), 0));
            if group.0 != public || group.1 != logical {
                return Err("legacy vehicle scope collision requires manual privacy repair".into());
            }
            group.2 += 1;
        }
        let mut repaired = 0;
        for (legacy, (public, _, count)) in groups {
            self.copy_privacy_activity(&legacy, &public)
                .await
                .map_err(|e| format!("copy legacy vehicle activity for privacy repair: {e}"))?;
            repaired += count;
        }
        Ok(repaired)
    }
    pub async fn repair_area_privacy(&self, since: Time) -> Result<usize> {
        let since = if since.is_zero() {
            epoch()
        } else {
            since.utc()
        };
        let items = self
            .db
            .list_areas(since, 0)
            .await
            .map_err(|e| format!("list area reports for privacy repair: {e}"))?;
        let mut logical_by_public = HashMap::new();
        let mut groups: BTreeMap<String, (String, String, Vec<AreaReport>)> = BTreeMap::new();
        for item in items {
            let stored = existing_area_scope(&item);
            let logical = area_scope(&area_input(&item));
            let public = area_id(&logical);
            if logical_by_public
                .insert(public.clone(), logical.clone())
                .is_some_and(|old| old != logical)
            {
                return Err("opaque area incident collision requires manual privacy repair".into());
            }
            if opaque_area(&stored) {
                if lower(stored.trim()) != public.trim_start_matches("area:") {
                    return Err("opaque area scope does not match its report".into());
                }
                continue;
            }
            let legacy = format!("area:{}", sanitize_key(&stored));
            let group = groups
                .entry(legacy)
                .or_insert_with(|| (public.clone(), logical.clone(), Vec::new()));
            if group.0 != public || group.1 != logical {
                return Err("legacy area scope collision requires manual privacy repair".into());
            }
            group.2.push(item);
        }
        let mut repaired = 0;
        for (legacy, (public, _, items)) in groups {
            self.copy_privacy_activity(&legacy, &public)
                .await
                .map_err(|e| format!("copy legacy area activity for privacy repair: {e}"))?;
            for mut item in items {
                item.scope_key = public.trim_start_matches("area:").into();
                self.db
                    .insert_area(&item)
                    .await
                    .map_err(|e| format!("rewrite legacy area report for privacy repair: {e}"))?;
                repaired += 1;
            }
        }
        let remaining = self
            .db
            .list_areas(since, 0)
            .await
            .map_err(|e| format!("verify area report privacy repair: {e}"))?;
        if remaining
            .iter()
            .any(|item| !opaque_area(&existing_area_scope(item)))
        {
            return Err("area report privacy repair left a readable scope".into());
        }
        Ok(repaired)
    }
    async fn copy_privacy_activity(&self, old: &str, new: &str) -> Result<()> {
        let old_votes = self.db.list_votes(old).await?;
        let new_votes = self.db.list_votes(new).await?;
        let mut old_events = self.db.list_vote_events(old, epoch(), 0).await?;
        let new_events = self.db.list_vote_events(new, epoch(), 0).await?;
        let mut votes = BTreeMap::new();
        for (incident, items) in [(old, old_votes), (new, new_votes)] {
            for mut vote in items {
                validate_vote(&vote, incident)?;
                vote.incident_id = new.into();
                merge_vote(&mut votes, vote)?;
            }
        }
        for (incident, items) in [(old, &old_events), (new, &new_events)] {
            for event in items {
                validate_event(event, incident)?;
                merge_vote(
                    &mut votes,
                    IncidentVote {
                        incident_id: new.into(),
                        user_id: event.user_id,
                        nickname: event.nickname.clone(),
                        value: event.value.clone(),
                        created_at: event.created_at,
                        updated_at: event.created_at,
                    },
                )?;
            }
        }
        let mut events = HashMap::<String, IncidentVoteEvent>::new();
        for event in new_events {
            validate_event(&event, new)?;
            if events
                .get(&event.id)
                .is_some_and(|old| !same_event(old, &event))
            {
                return Err("conflicting opaque vote event requires manual privacy repair".into());
            }
            events.insert(event.id.clone(), event);
        }
        old_events.sort_by(|a, b| a.created_at.cmp(&b.created_at).then(a.id.cmp(&b.id)));
        for mut event in old_events {
            validate_event(&event, old)?;
            if let Some(previous) = events.get(&event.id) {
                if !same_event(previous, &event) {
                    return Err("conflicting vote event requires manual privacy repair".into());
                }
                continue;
            }
            event.incident_id = new.into();
            let vote = votes
                .get(&event.user_id)
                .ok_or("vote event has no recoverable current vote")?;
            self.db.record_vote(vote, &event).await?;
            events.insert(event.id.clone(), event);
        }
        for vote in votes.values() {
            self.db.upsert_vote(vote).await?;
        }
        let old_comments = self.db.list_comments(old, 0).await?;
        let new_comments = self.db.list_comments(new, 0).await?;
        let mut comments = HashMap::<String, IncidentComment>::new();
        for comment in new_comments {
            validate_comment(&comment, new)?;
            if comments
                .get(&comment.id)
                .is_some_and(|old| !same_comment(old, &comment))
            {
                return Err("conflicting opaque comment requires manual privacy repair".into());
            }
            comments.insert(comment.id.clone(), comment);
        }
        for mut comment in old_comments {
            validate_comment(&comment, old)?;
            if let Some(previous) = comments.get(&comment.id) {
                if !same_comment(previous, &comment) {
                    return Err("conflicting comment requires manual privacy repair".into());
                }
                continue;
            }
            comment.incident_id = new.into();
            self.db.insert_comment(&comment).await?;
            comments.insert(comment.id.clone(), comment);
        }
        Ok(())
    }
}
fn times(created: Time, updated: Time) -> (Time, Time) {
    let created = if created.is_zero() { updated } else { created };
    let updated = if updated.is_zero() { created } else { updated };
    (created.utc(), updated.utc())
}
fn merge_vote(merged: &mut BTreeMap<i64, IncidentVote>, mut candidate: IncidentVote) -> Result<()> {
    candidate.nickname = candidate.nickname.trim().into();
    (candidate.created_at, candidate.updated_at) =
        times(candidate.created_at, candidate.updated_at);
    let Some(existing) = merged.get_mut(&candidate.user_id) else {
        merged.insert(candidate.user_id, candidate);
        return Ok(());
    };
    (existing.created_at, existing.updated_at) = times(existing.created_at, existing.updated_at);
    let earliest = if existing.created_at.is_zero() {
        candidate.created_at
    } else if candidate.created_at.is_zero() {
        existing.created_at
    } else {
        existing.created_at.min(candidate.created_at)
    };
    if candidate.updated_at > existing.updated_at {
        candidate.created_at = earliest;
        *existing = candidate;
    } else if candidate.updated_at < existing.updated_at {
        existing.created_at = earliest;
    } else {
        if existing.value != candidate.value {
            return Err("conflicting current vote requires manual privacy repair".into());
        }
        if !existing.nickname.is_empty()
            && !candidate.nickname.is_empty()
            && existing.nickname != candidate.nickname
        {
            return Err("conflicting current voter requires manual privacy repair".into());
        }
        if existing.nickname.is_empty() {
            existing.nickname = candidate.nickname;
        }
        existing.created_at = earliest;
    }
    Ok(())
}
fn valid_value(value: &str) -> bool {
    matches!(value, "ONGOING" | "CLEARED")
}
fn validate_vote(v: &IncidentVote, incident: &str) -> Result<()> {
    if v.incident_id.trim() != incident.trim() || v.user_id <= 0 || !valid_value(&v.value) {
        return Err("invalid current vote requires manual privacy repair".into());
    }
    let (created, updated) = times(v.created_at, v.updated_at);
    if created.is_zero() || updated.is_zero() {
        return Err("undated current vote requires manual privacy repair".into());
    }
    Ok(())
}
fn validate_event(v: &IncidentVoteEvent, incident: &str) -> Result<()> {
    if v.id.trim().is_empty()
        || v.incident_id.trim() != incident.trim()
        || v.user_id <= 0
        || !valid_value(&v.value)
        || v.source.trim().is_empty()
        || v.created_at.is_zero()
    {
        return Err("invalid vote event requires manual privacy repair".into());
    }
    Ok(())
}
fn validate_comment(v: &IncidentComment, incident: &str) -> Result<()> {
    if v.id.trim().is_empty()
        || v.incident_id.trim() != incident.trim()
        || v.user_id <= 0
        || v.body.trim().is_empty()
        || v.created_at.is_zero()
    {
        return Err("invalid comment requires manual privacy repair".into());
    }
    Ok(())
}
fn same_event(a: &IncidentVoteEvent, b: &IncidentVoteEvent) -> bool {
    a.id.trim() == b.id.trim()
        && a.user_id == b.user_id
        && a.nickname.trim() == b.nickname.trim()
        && a.value == b.value
        && a.source == b.source
        && a.created_at == b.created_at
}
fn same_comment(a: &IncidentComment, b: &IncidentComment) -> bool {
    a.id.trim() == b.id.trim()
        && a.user_id == b.user_id
        && a.nickname.trim() == b.nickname.trim()
        && a.body.trim() == b.body.trim()
        && a.created_at == b.created_at
}
