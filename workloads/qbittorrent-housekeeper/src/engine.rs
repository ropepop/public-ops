use crate::{
    config::{Config, clean_path},
    qbit::{Api, Torrent},
};
use anyhow::{Context, Result, ensure};
use chrono::{DateTime, Utc};
use serde::Serialize;
use std::{collections::HashSet, ffi::CString, mem::MaybeUninit};

const ADMITTED: &str = "retention-admitted";
const WAITING: &str = "retention-waiting";
const REJECTED: &str = "retention-rejected";
const KEEP: &str = "retention-keep";

#[derive(Clone, Serialize)]
pub struct Snapshot {
    pub healthy: bool,
    pub last_attempt: DateTime<Utc>,
    pub last_success: DateTime<Utc>,
    #[serde(skip_serializing_if = "String::is_empty")]
    pub last_error: String,
    pub message: String,
    pub torrent_count: usize,
    pub admitted: usize,
    pub waiting: usize,
    pub rejected: usize,
    pub kept: usize,
    pub unmanaged: usize,
    pub admitted_this_poll: usize,
    pub deletions_requested: usize,
    pub used_bytes: i64,
    pub reserved_bytes: i64,
    pub committed_bytes: i64,
    pub soft_cap_bytes: i64,
}

impl Default for Snapshot {
    fn default() -> Self {
        let zero = DateTime::parse_from_rfc3339("0001-01-01T00:00:00Z")
            .unwrap()
            .to_utc();
        Self {
            healthy: false,
            last_attempt: zero,
            last_success: zero,
            last_error: String::new(),
            message: "waiting for first reconciliation".to_owned(),
            torrent_count: 0,
            admitted: 0,
            waiting: 0,
            rejected: 0,
            kept: 0,
            unmanaged: 0,
            admitted_this_poll: 0,
            deletions_requested: 0,
            used_bytes: 0,
            reserved_bytes: 0,
            committed_bytes: 0,
            soft_cap_bytes: 0,
        }
    }
}

struct Item {
    torrent: Torrent,
    tags: HashSet<String>,
    block_admission: bool,
}

impl Item {
    fn new(torrent: Torrent) -> Self {
        let tags = torrent
            .tags
            .split(',')
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(str::to_owned)
            .collect();
        Self {
            torrent,
            tags,
            block_admission: false,
        }
    }
    fn has(&self, tag: &str) -> bool {
        self.tags.contains(tag)
    }
    async fn stop(&mut self, api: &Api) -> Result<()> {
        api.mutate("stop", &self.torrent.hash, None).await?;
        self.torrent.state = "stoppedDL".to_owned();
        Ok(())
    }
    async fn start(&mut self, api: &Api) -> Result<()> {
        api.mutate("start", &self.torrent.hash, None).await?;
        self.torrent.state = "downloading".to_owned();
        Ok(())
    }
    async fn add(&mut self, api: &Api, tag: &str) -> Result<()> {
        api.mutate("addTags", &self.torrent.hash, Some(("tags", tag)))
            .await?;
        self.tags.insert(tag.to_owned());
        Ok(())
    }
    async fn remove(&mut self, api: &Api, tags: &[&str]) -> Result<()> {
        let present: Vec<_> = tags.iter().copied().filter(|tag| self.has(tag)).collect();
        if !present.is_empty() {
            api.mutate(
                "removeTags",
                &self.torrent.hash,
                Some(("tags", &present.join(","))),
            )
            .await?;
            for tag in present {
                self.tags.remove(tag);
            }
        }
        Ok(())
    }
}

pub async fn reconcile(api: &Api, cfg: &Config, now: DateTime<Utc>) -> Result<Snapshot> {
    let torrents = api.list().await.context("list torrents")?;
    let used = used_bytes(&cfg.download_path).context("measure storage")?;
    let mut items: Vec<Item> = torrents.into_iter().map(Item::new).collect();
    let mut eligible: Vec<_> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            let t = &item.torrent;
            !item.has(KEEP)
                && paths_inside(t, &cfg.download_path)
                && complete(t)
                && t.completion_on > 0
                && t.ratio.is_finite()
                && t.ratio >= cfg.min_ratio
                && DateTime::from_timestamp(t.completion_on, 0).is_some_and(|completed| {
                    now.signed_duration_since(completed)
                        .to_std()
                        .is_ok_and(|age| age >= cfg.min_age)
                })
        })
        .map(|(i, _)| i)
        .collect();
    eligible.sort_by_key(|&i| sort_key(&items[i].torrent));
    if !eligible.is_empty() {
        for &i in &eligible {
            api.mutate(
                "delete",
                &items[i].torrent.hash,
                Some(("deleteFiles", "true")),
            )
            .await?;
        }
        let mut status = snapshot(&items, used, cfg.soft_cap, now);
        status.deletions_requested = eligible.len();
        status.message =
            "eligible deletions submitted; admission deferred for a fresh storage measurement"
                .to_owned();
        return Ok(status);
    }

    for item in &mut items {
        // Preserve the API snapshot's original state during normalization.
        let was_stopped = stopped(&item.torrent.state);
        if !paths_inside(&item.torrent, &cfg.download_path)
            || (metadata_ready(&item.torrent) && item.torrent.size > cfg.soft_cap)
        {
            if !was_stopped {
                item.stop(api).await?;
            }
            if !item.has(REJECTED) {
                item.add(api, REJECTED).await?;
            }
            item.remove(api, &[WAITING, ADMITTED]).await?;
            continue;
        }
        if !metadata_ready(&item.torrent) {
            continue;
        }
        if item.has(REJECTED) {
            if !was_stopped {
                item.stop(api).await?;
            }
            item.add(api, WAITING).await?;
            item.remove(api, &[REJECTED]).await?;
        }
        if item.has(ADMITTED) {
            continue;
        }
        if item.has(WAITING) {
            if !was_stopped {
                item.stop(api).await?;
                item.block_admission = true;
            }
            continue;
        }
        if !was_stopped {
            item.stop(api).await?;
            item.block_admission = true;
        }
        item.add(api, WAITING).await?;
    }

    for i in 0..items.len() {
        if !items[i].has(ADMITTED) || !items[i].has(WAITING) || items[i].has(REJECTED) {
            continue;
        }
        if !fits(&items, i, used, cfg.soft_cap, &[]) {
            if !stopped(&items[i].torrent.state) {
                items[i].stop(api).await?;
            }
            continue;
        }
        if stopped(&items[i].torrent.state) {
            items[i].start(api).await?;
        }
        items[i].remove(api, &[WAITING]).await?;
    }

    let mut candidates: Vec<_> = items
        .iter()
        .enumerate()
        .filter(|(_, item)| {
            !item.block_admission
                && metadata_ready(&item.torrent)
                && item.torrent.size <= cfg.soft_cap
                && item.has(WAITING)
                && !item.has(ADMITTED)
                && !item.has(REJECTED)
        })
        .map(|(i, _)| i)
        .collect();
    candidates.sort_by_key(|&i| sort_key(&items[i].torrent));
    let mut admitted = 0;
    for candidate in candidates {
        if !stopped(&items[candidate].torrent.state) {
            continue;
        }
        if fits(&items, candidate, used, cfg.soft_cap, &[]) {
            items[candidate].add(api, ADMITTED).await?;
            items[candidate].start(api).await?;
            items[candidate].remove(api, &[WAITING, REJECTED]).await?;
            admitted += 1;
            continue;
        }
        let mut eligible: Vec<_> = items
            .iter()
            .enumerate()
            .filter(|(_, item)| {
                item.has(ADMITTED)
                    && !item.has(WAITING)
                    && !item.has(REJECTED)
                    && !item.has(KEEP)
                    && paths_inside(&item.torrent, &cfg.download_path)
                    && pressure_metadata(&item.torrent, now)
            })
            .map(|(i, _)| i)
            .collect();
        eligible.sort_by_key(|&i| (items[i].torrent.added_on, items[i].torrent.hash.clone()));
        let count = pressure_eviction_count(&items, candidate, used, cfg.soft_cap, &eligible);
        if count > 0 {
            for &i in &eligible[..count] {
                api.mutate(
                    "delete",
                    &items[i].torrent.hash,
                    Some(("deleteFiles", "true")),
                )
                .await?;
            }
            let mut status = snapshot(&items, used, cfg.soft_cap, now);
            status.deletions_requested = count;
            status.message =
                "pressure evictions submitted; admission deferred for a fresh storage measurement"
                    .to_owned();
            return Ok(status);
        }
        // Preserve oldest-first admission even if a smaller, newer torrent fits.
        break;
    }
    let mut status = snapshot(&items, used, cfg.soft_cap, now);
    status.admitted_this_poll = admitted;
    status.message = if status.waiting > 0 {
        "one or more torrents are waiting for reservation or filesystem capacity"
    } else {
        "policy reconciled"
    }
    .to_owned();
    Ok(status)
}

fn snapshot(items: &[Item], used: i64, cap: i64, now: DateTime<Utc>) -> Snapshot {
    let mut status = Snapshot {
        healthy: true,
        last_attempt: now,
        last_success: now,
        torrent_count: items.len(),
        used_bytes: used,
        soft_cap_bytes: cap,
        ..Snapshot::default()
    };
    let mut materialized = 0_i64;
    for item in items {
        if item.has(REJECTED) {
            status.rejected += 1;
        } else if item.has(ADMITTED) {
            status.admitted += 1;
            status.reserved_bytes = add(status.reserved_bytes, item.torrent.size);
            materialized = add(materialized, materialized_bytes(&item.torrent));
        } else if item.has(WAITING) {
            status.waiting += 1;
        } else {
            status.unmanaged += 1;
        }
        if item.has(KEEP) {
            status.kept += 1;
        }
    }
    status.committed_bytes = add((used - materialized).max(0), status.reserved_bytes);
    status
}

fn fits(items: &[Item], candidate: usize, used: i64, cap: i64, evicted: &[usize]) -> bool {
    let mut predicted = used;
    for &i in evicted {
        predicted = (predicted - materialized_bytes(&items[i].torrent)).max(0);
    }
    let reserved = reserved_bytes(items, candidate, evicted);
    let mut materialized = 0;
    for (i, item) in items.iter().enumerate() {
        if i == candidate || !item.has(ADMITTED) || item.has(REJECTED) || evicted.contains(&i) {
            continue;
        }
        materialized = add(materialized, materialized_bytes(&item.torrent));
    }
    materialized = add(materialized, materialized_bytes(&items[candidate].torrent));
    reserved <= cap && predicted <= cap && add((predicted - materialized).max(0), reserved) <= cap
}

fn reserved_bytes(items: &[Item], candidate: usize, evicted: &[usize]) -> i64 {
    items.iter().enumerate().fold(0, |reserved, (i, item)| {
        if i == candidate || (item.has(ADMITTED) && !item.has(REJECTED) && !evicted.contains(&i)) {
            add(reserved, item.torrent.size)
        } else {
            reserved
        }
    })
}

fn pressure_eviction_count(
    items: &[Item],
    candidate: usize,
    used: i64,
    cap: i64,
    eligible: &[usize],
) -> usize {
    for count in 0..=eligible.len() {
        let evicted = &eligible[..count];
        if reserved_bytes(items, candidate, evicted) <= cap {
            // Unreclaimed or untracked blocks must never enlarge the reservation-selected batch.
            return if fits(items, candidate, used, cap, evicted) {
                count
            } else {
                0
            };
        }
    }
    0
}

fn metadata_ready(t: &Torrent) -> bool {
    t.size > 0 && !["metaDL", "checkingResumeData"].contains(&t.state.as_str())
}
fn stopped(state: &str) -> bool {
    state.starts_with("stopped") || state.starts_with("paused")
}
fn valid_identity(t: &Torrent) -> bool {
    !t.hash.trim().is_empty() && t.hash.trim() == t.hash && t.state.trim() == t.state
}
fn complete(t: &Torrent) -> bool {
    valid_identity(t)
        && t.size > 0
        && t.completed == t.size
        && t.amount_left == 0
        && t.progress == 1.0
        && [
            "uploading",
            "pausedup",
            "queuedup",
            "stalledup",
            "forcedup",
            "stoppedup",
        ]
        .contains(&t.state.to_lowercase().as_str())
}
fn pressure_metadata(t: &Torrent, now: DateTime<Utc>) -> bool {
    valid_identity(t)
        && t.size > 0
        && t.completed >= 0
        && t.completed <= t.size
        && t.amount_left >= 0
        && t.amount_left <= t.size
        && t.completed == t.size - t.amount_left
        && t.progress.is_finite()
        && (0.0..=1.0).contains(&t.progress)
        && (t.progress - t.completed as f64 / t.size as f64).abs() <= 0.000001
        && t.added_on > 0
        && t.added_on <= now.timestamp()
        && [
            "downloading",
            "forceddl",
            "queueddl",
            "stalleddl",
            "pauseddl",
            "stoppeddl",
            "uploading",
            "forcedup",
            "queuedup",
            "stalledup",
            "pausedup",
            "stoppedup",
        ]
        .contains(&t.state.to_lowercase().as_str())
}
fn paths_inside(t: &Torrent, root: &str) -> bool {
    let root = clean_path(root);
    let inside = |path: &str| {
        path.starts_with('/') && {
            let path = clean_path(path);
            path == root || path.starts_with(&format!("{root}/"))
        }
    };
    inside(&t.save_path) && (t.download_path.is_empty() || inside(&t.download_path))
}
fn sort_key(t: &Torrent) -> (i64, String) {
    (
        if t.completion_on > 0 {
            t.completion_on
        } else if t.added_on > 0 {
            t.added_on
        } else {
            i64::MAX
        },
        t.hash.clone(),
    )
}
fn materialized_bytes(t: &Torrent) -> i64 {
    t.completed.max(0).min(t.size.max(0))
}
fn add(a: i64, b: i64) -> i64 {
    a.saturating_add(b.max(0))
}

// libc's statfs field widths/signs differ between Linux and macOS.
#[allow(clippy::useless_conversion, clippy::unnecessary_fallible_conversions)]
fn used_bytes(path: &str) -> Result<i64> {
    let path = CString::new(path)?;
    let mut stats = MaybeUninit::<libc::statfs>::uninit();
    // statfs writes the complete platform-native structure on success.
    let result = unsafe { libc::statfs(path.as_ptr(), stats.as_mut_ptr()) };
    if result != 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    let stats = unsafe { stats.assume_init() };
    let blocks = u64::try_from(stats.f_blocks).context("invalid block count")?;
    let free = u64::try_from(stats.f_bfree).context("invalid free block count")?;
    let block_size = u64::try_from(stats.f_bsize).context("invalid block size")?;
    ensure!(free <= blocks, "invalid block counts");
    let used = (blocks - free)
        .checked_mul(block_size)
        .context("usage overflow")?;
    i64::try_from(used).context("usage overflow")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(size: i64, completed: i64, admitted: bool) -> Item {
        Item::new(Torrent {
            size,
            completed,
            tags: if admitted { ADMITTED } else { WAITING }.into(),
            ..Torrent::default()
        })
    }

    #[test]
    fn unreclaimed_blocks_do_not_trigger_another_eviction() {
        let before = [item(40, 40, true), item(60, 60, true), item(30, 0, false)];
        assert_eq!(pressure_eviction_count(&before, 2, 100, 100, &[0, 1]), 1);
        let after = [item(60, 60, true), item(30, 0, false)];
        assert_eq!(pressure_eviction_count(&after, 1, 100, 100, &[0]), 0);
        assert!(!fits(&after, 1, 100, 100, &[]));
        assert!(fits(&after, 1, 60, 100, &[]));
    }

    #[test]
    fn unexplained_usage_does_not_enlarge_the_minimum_batch() {
        let items = [item(40, 40, true), item(60, 60, true), item(30, 0, false)];
        assert!(fits(&items, 2, 120, 100, &[0, 1]));
        assert_eq!(pressure_eviction_count(&items, 2, 120, 100, &[0, 1]), 0);
    }

    #[test]
    fn current_capacity_handles_downloads_and_unrelated_writes() {
        let downloading = [item(60, 40, true), item(30, 0, false)];
        assert!(fits(&downloading, 1, 40, 100, &[]));
        let unrelated_writes = [item(60, 0, true), item(30, 0, false)];
        assert!(!fits(&unrelated_writes, 1, 40, 100, &[]));
        assert_eq!(
            pressure_eviction_count(&unrelated_writes, 1, 40, 100, &[0]),
            0
        );
    }

    #[test]
    fn partial_batch_recomputes_only_the_remaining_reservation_deficit() {
        let before = [
            item(20, 20, true),
            item(40, 40, true),
            item(40, 40, true),
            item(50, 0, false),
        ];
        assert_eq!(pressure_eviction_count(&before, 3, 100, 100, &[0, 1, 2]), 2);
        let after = [item(40, 40, true), item(40, 40, true), item(50, 0, false)];
        assert_eq!(pressure_eviction_count(&after, 2, 100, 100, &[0, 1]), 0);
        assert_eq!(pressure_eviction_count(&after, 2, 80, 100, &[0, 1]), 1);
    }
}
