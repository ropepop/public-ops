//! All application records are private. Only caller-scoped, bounded projections are public.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use spacetimedb::{Identity, ReducerContext, ScheduleAt, SpacetimeType, Table, ViewContext};

#[spacetimedb::table(accessor = config)]
pub struct Config {
    #[primary_key]
    id: u8,
    owner: Identity,
    admin: Identity,
    uploader: Identity,
    issuer: String,
    audience: String,
}
#[spacetimedb::table(accessor = binding)]
#[derive(Clone)]
pub struct Binding {
    #[primary_key]
    identity: Identity,
    #[index(btree)]
    profile: String,
}
#[spacetimedb::table(accessor = account_identity)]
pub struct AccountIdentity {
    #[primary_key]
    identity: Identity,
    #[index(btree)]
    profile: String,
}
#[spacetimedb::table(accessor = profile)]
#[derive(Clone)]
pub struct Profile {
    #[primary_key]
    id: String,
    name: String,
    age: u8,
    bio: String,
    interests: Vec<String>,
    language: String,
    lat: f64,
    lng: f64,
    #[index(btree)]
    band: i32,
    last_seen: i64,
    account: bool,
    suspended: bool,
    window: i64,
    actions: u32,
    upload_day: i64,
    upload_bytes: u64,
}
#[spacetimedb::table(accessor = profile_location)]
pub struct ProfileLocation {
    #[primary_key]
    id: String,
    source: String,
    updated_at: i64,
}
#[spacetimedb::table(accessor = selection)]
#[derive(Clone)]
pub struct Selection {
    #[primary_key]
    identity: Identity,
    west: f64,
    south: f64,
    east: f64,
    north: f64,
    conversation: String,
    before: i64,
    media: String,
    thumbnail: bool,
}
#[spacetimedb::table(accessor = edge)]
#[derive(Clone)]
pub struct Edge {
    #[primary_key]
    id: String,
    #[index(btree)]
    owner: String,
    #[index(btree)]
    target: String,
    kind: String,
}
#[spacetimedb::table(accessor = conversation)]
#[derive(Clone)]
pub struct Conversation {
    #[primary_key]
    id: String,
    #[index(btree)]
    owner: String,
    target: String,
    unread: u32,
    last_text: String,
    last_at: i64,
    #[default(0i64)]
    history_tail: i64,
    #[default(false)]
    history_ready: bool,
}
#[spacetimedb::table(
    accessor = message,
    index(accessor = history_order, btree(columns = [thread, history_rank])),
    index(accessor = media_witness, btree(columns = [media_id, recipient, thread, first_media_share]))
)]
#[derive(Clone)]
pub struct Message {
    #[primary_key]
    id: String,
    #[index(btree)]
    thread: String,
    #[index(btree)]
    sender: String,
    #[index(btree)]
    recipient: String,
    text: String,
    media_id: String,
    location: bool,
    lat: f64,
    lng: f64,
    created_at: i64,
    #[default(0i64)]
    history_rank: i64,
    #[default(false)]
    first_media_share: bool,
}
#[spacetimedb::table(accessor = media_meta)]
#[derive(Clone)]
pub struct MediaMeta {
    #[primary_key]
    id: String,
    #[index(btree)]
    owner: String,
    private: bool,
    #[index(btree)]
    pending: bool,
    approved: bool,
    created_at: i64,
}
#[spacetimedb::table(accessor = media_blob)]
pub struct MediaBlob {
    #[primary_key]
    id: String,
    bytes: Vec<u8>,
}
#[spacetimedb::table(accessor = media_thumbnail)]
pub struct MediaThumbnail {
    #[primary_key]
    id: String,
    bytes: Vec<u8>,
}
#[spacetimedb::table(accessor = listing)]
#[derive(Clone)]
pub struct Listing {
    #[primary_key]
    id: String,
    #[index(btree)]
    owner: String,
    kind: String,
    title: String,
    description: String,
    lat: f64,
    lng: f64,
    #[index(btree)]
    band: i32,
    starts_at: i64,
}
#[spacetimedb::table(accessor = attendance)]
pub struct Attendance {
    #[primary_key]
    id: String,
    #[index(btree)]
    listing: String,
    #[index(btree)]
    member: String,
}
#[spacetimedb::table(accessor = report)]
#[derive(Clone)]
pub struct Report {
    #[primary_key]
    id: String,
    #[index(btree)]
    reporter: String,
    #[index(btree)]
    target: String,
    reason: String,
    #[index(btree)]
    open: bool,
    created_at: i64,
}
#[spacetimedb::table(accessor = account_link)]
pub struct AccountLink {
    #[primary_key]
    hash: String,
    #[index(btree)]
    profile: String,
    expires: i64,
}
#[spacetimedb::table(accessor = session_expiration, scheduled(expire_session))]
pub struct SessionExpiration {
    #[primary_key]
    #[auto_inc]
    id: u64,
    #[unique]
    identity: Identity,
    scheduled_at: ScheduleAt,
}
#[spacetimedb::table(accessor = cleanup_schedule, scheduled(cleanup))]
pub struct CleanupSchedule {
    #[primary_key]
    #[auto_inc]
    id: u64,
    scheduled_at: ScheduleAt,
}

fn now(ctx: &ReducerContext) -> i64 {
    ctx.timestamp.to_micros_since_unix_epoch() / 1000
}
fn key(a: &str, b: &str, kind: &str) -> String {
    format!("{a}:{b}:{kind}")
}
fn thread(a: &str, b: &str) -> String {
    if a < b {
        key(a, b, "chat")
    } else {
        key(b, a, "chat")
    }
}
fn hash(value: &str) -> String {
    format!("{:x}", Sha256::digest(value.as_bytes()))
}
fn string(v: &Value, field: &str, max: usize) -> Result<String, String> {
    let value = v.get(field).and_then(Value::as_str).unwrap_or("").trim();
    if value.chars().count() > max || value.chars().any(|c| c.is_control() && c != '\n') {
        return Err(format!("invalid_{field}"));
    }
    Ok(value.into())
}
fn coords(lat: f64, lng: f64) -> Result<(f64, f64), String> {
    if !lat.is_finite()
        || !lng.is_finite()
        || !(55.5..=58.2).contains(&lat)
        || !(20.5..=28.5).contains(&lng)
    {
        return Err("location_outside_latvia".into());
    }
    // Coarse fixed cells avoid averaging attacks against randomly jittered coordinates.
    Ok(((lat * 100.0).round() / 100.0, (lng * 100.0).round() / 100.0))
}
fn point(v: &Value) -> Result<(f64, f64), String> {
    coords(
        v["lat"].as_f64().ok_or("invalid_lat")?,
        v["lng"].as_f64().ok_or("invalid_lng")?,
    )
}
fn language(value: &str) -> String {
    if ["lv", "en", "ru"].contains(&value) {
        value.into()
    } else {
        "lv".into()
    }
}
macro_rules! blocked {
    ($ctx:expr,$a:expr,$b:expr) => {
        $ctx.db.edge().id().find(key($a, $b, "block")).is_some()
            || $ctx.db.edge().id().find(key($b, $a, "block")).is_some()
    };
}
macro_rules! me {
    ($ctx:expr) => {
        $ctx.db
            .binding()
            .identity()
            .find($ctx.sender())
            .and_then(|b| $ctx.db.profile().id().find(&b.profile))
            .filter(|p| !p.suspended)
    };
}
macro_rules! admin {
    ($ctx:expr) => {
        $ctx.db.config().id().find(0).is_some_and(|c| {
            c.admin == $ctx.sender()
                || c.owner == $ctx.sender()
                || $ctx
                    .db
                    .account_identity()
                    .identity()
                    .find(c.admin)
                    .zip($ctx.db.binding().identity().find($ctx.sender()))
                    .is_some_and(|(a, b)| a.profile == b.profile)
        })
    };
}

#[spacetimedb::reducer(init)]
pub fn init(ctx: &ReducerContext) {
    ctx.db.config().insert(Config {
        id: 0,
        owner: ctx.sender(),
        admin: ctx.sender(),
        uploader: ctx.sender(),
        issuer: String::new(),
        audience: String::new(),
    });
    ctx.db.cleanup_schedule().insert(CleanupSchedule {
        id: 0,
        scheduled_at: ScheduleAt::Interval(std::time::Duration::from_secs(3600).into()),
    });
}

#[spacetimedb::reducer]
pub fn configure(
    ctx: &ReducerContext,
    admin: Identity,
    uploader: Identity,
    issuer: String,
    audience: String,
) -> Result<(), String> {
    let mut c = ctx.db.config().id().find(0).ok_or("missing_config")?;
    if c.owner != ctx.sender() {
        return Err("forbidden".into());
    }
    if issuer.len() > 200 || audience.len() > 200 {
        return Err("invalid_config".into());
    }
    c.admin = admin;
    c.uploader = uploader;
    c.issuer = issuer;
    c.audience = audience;
    ctx.db.config().id().update(c);
    Ok(())
}

fn account_auth(ctx: &ReducerContext) -> bool {
    let Some(c) = ctx.db.config().id().find(0) else {
        return false;
    };
    let Some(jwt) = ctx.sender_auth().jwt() else {
        return false;
    };
    let Ok(v) = serde_json::from_str::<Value>(jwt.raw_payload()) else {
        return false;
    };
    !c.issuer.is_empty()
        && !c.audience.is_empty()
        && v["iss"].as_str() == Some(c.issuer.as_str())
        && (v["aud"].as_str() == Some(c.audience.as_str())
            || v["aud"]
                .as_array()
                .is_some_and(|a| a.iter().any(|x| x.as_str() == Some(c.audience.as_str()))))
}

#[spacetimedb::reducer]
pub fn enter(ctx: &ReducerContext, adult: bool, locale: String) -> Result<(), String> {
    if !adult {
        return Err("adults_only".into());
    }
    if ctx.db.config().id().find(0).is_some_and(|c| {
        !c.issuer.is_empty()
            && ctx
                .sender_auth()
                .jwt()
                .is_some_and(|j| j.issuer() == c.issuer)
    }) {
        return Err("account_session_required".into());
    }
    if let Some(b) = ctx.db.binding().identity().find(ctx.sender()) {
        if ctx
            .db
            .profile()
            .id()
            .find(b.profile)
            .is_some_and(|p| p.suspended)
        {
            return Err("account_suspended".into());
        }
        return Ok(());
    }
    let id = ctx.new_uuid_v4().map_err(|_| "id_unavailable")?.to_string();
    ctx.db.profile().insert(Profile {
        id: id.clone(),
        name: "".into(),
        age: 18,
        bio: "".into(),
        interests: vec![],
        language: language(&locale),
        lat: 56.95,
        lng: 24.11,
        band: 113,
        last_seen: now(ctx),
        account: false,
        suspended: false,
        window: 0,
        actions: 0,
        upload_day: 0,
        upload_bytes: 0,
    });
    bind_session(ctx, ctx.sender(), id);
    Ok(())
}

fn actor(ctx: &ReducerContext) -> Result<Profile, String> {
    me!(ctx).ok_or("not_authenticated".into())
}
fn limited(ctx: &ReducerContext) -> Result<Profile, String> {
    let p = actor(ctx)?;
    limited_profile(ctx, p)
}
fn limited_profile(ctx: &ReducerContext, mut p: Profile) -> Result<Profile, String> {
    let minute = now(ctx) / 60_000;
    if p.window != minute {
        p.window = minute;
        p.actions = 0;
    }
    if p.actions >= 100 {
        return Err("rate_limited".into());
    }
    p.actions += 1;
    p.last_seen = now(ctx);
    ctx.db.profile().id().update(p.clone());
    Ok(p)
}

#[spacetimedb::reducer]
pub fn select(
    ctx: &ReducerContext,
    west: f64,
    south: f64,
    east: f64,
    north: f64,
    conversation: String,
    before: i64,
    media: String,
    thumbnail: bool,
) -> Result<(), String> {
    let mut p = actor(ctx)?;
    if ![west, south, east, north].iter().all(|x| x.is_finite())
        || west > east
        || south > north
        || conversation.len() > 80
        || media.len() > 80
    {
        return Err("invalid_selection".into());
    }
    let s = Selection {
        identity: ctx.sender(),
        west: west.max(20.5),
        south: south.max(55.5),
        east: east.min(28.5),
        north: north.min(58.2),
        conversation,
        before,
        media,
        thumbnail,
    };
    if ctx.db.selection().identity().find(ctx.sender()).is_some() {
        ctx.db.selection().identity().update(s);
    } else {
        ctx.db.selection().insert(s);
    }
    if now(ctx) - p.last_seen > 60_000 {
        p.last_seen = now(ctx);
        ctx.db.profile().id().update(p);
    }
    Ok(())
}

#[spacetimedb::reducer]
pub fn leave(ctx: &ReducerContext) {
    ctx.db.binding().identity().delete(ctx.sender());
    ctx.db.selection().identity().delete(ctx.sender());
    ctx.db.session_expiration().identity().delete(ctx.sender());
}
fn bind_session(ctx: &ReducerContext, identity: Identity, profile: String) {
    ctx.db.binding().insert(Binding { identity, profile });
    ctx.db.session_expiration().insert(SessionExpiration {
        id: 0,
        identity,
        scheduled_at: ScheduleAt::Time(ctx.timestamp + std::time::Duration::from_secs(30 * 86400)),
    });
}
#[spacetimedb::reducer]
pub fn expire_session(ctx: &ReducerContext, job: SessionExpiration) -> Result<(), String> {
    if !ctx.sender_auth().is_internal() {
        return Err("forbidden".into());
    }
    ctx.db.binding().identity().delete(job.identity);
    ctx.db.selection().identity().delete(job.identity);
    Ok(())
}

#[spacetimedb::reducer]
pub fn select_media(ctx: &ReducerContext, media: String, thumbnail: bool) -> Result<(), String> {
    actor(ctx)?;
    if media.len() > 80 {
        return Err("invalid_selection".into());
    }
    let mut s = ctx
        .db
        .selection()
        .identity()
        .find(ctx.sender())
        .unwrap_or(Selection {
            identity: ctx.sender(),
            west: 23.8,
            south: 56.8,
            east: 24.4,
            north: 57.1,
            conversation: String::new(),
            before: 0,
            media: String::new(),
            thumbnail: false,
        });
    s.media = media;
    s.thumbnail = thumbnail;
    if ctx.db.selection().identity().find(ctx.sender()).is_some() {
        ctx.db.selection().identity().update(s);
    } else {
        ctx.db.selection().insert(s);
    }
    Ok(())
}

#[spacetimedb::reducer]
pub fn begin_link(ctx: &ReducerContext, secret_hash: String) -> Result<(), String> {
    let p = actor(ctx)?;
    if p.account || secret_hash.len() != 64 || !secret_hash.bytes().all(|x| x.is_ascii_hexdigit()) {
        return Err("invalid_link".into());
    }
    for old in ctx.db.account_link().profile().filter(&p.id) {
        ctx.db.account_link().hash().delete(old.hash);
    }
    ctx.db.account_link().insert(AccountLink {
        hash: secret_hash,
        profile: p.id,
        expires: now(ctx) + 600_000,
    });
    Ok(())
}

#[spacetimedb::reducer]
pub fn claim_account(
    ctx: &ReducerContext,
    secret: String,
    session: Identity,
) -> Result<(), String> {
    if !account_auth(ctx) || session == ctx.sender() {
        return Err("invalid_account_provider".into());
    }
    if ctx.db.binding().identity().find(session).is_some() {
        return Err("session_already_bound".into());
    }
    // OIDC identities never read profile views: audience is checked here, then a fresh opaque
    // native database identity owns the browser session. ViewContext only exposes identity.
    if let Some(account) = ctx.db.account_identity().identity().find(ctx.sender()) {
        let p = ctx
            .db
            .profile()
            .id()
            .find(&account.profile)
            .filter(|p| !p.suspended)
            .ok_or("account_suspended")?;
        bind_session(ctx, session, p.id);
        return Ok(());
    }
    if secret.is_empty() {
        return Err("adult_guest_required".into());
    }
    let claim = ctx
        .db
        .account_link()
        .hash()
        .find(hash(&secret))
        .ok_or("invalid_link")?;
    if claim.expires < now(ctx) {
        return Err("link_expired".into());
    }
    let mut p = ctx
        .db
        .profile()
        .id()
        .find(&claim.profile)
        .ok_or("missing_profile")?;
    if p.account || p.suspended {
        return Err("invalid_link".into());
    }
    for b in ctx.db.binding().profile().filter(&p.id) {
        ctx.db.binding().identity().delete(b.identity);
        ctx.db.session_expiration().identity().delete(b.identity);
        ctx.db.selection().identity().delete(b.identity);
    }
    p.account = true;
    ctx.db.profile().id().update(p.clone());
    ctx.db.account_identity().insert(AccountIdentity {
        identity: ctx.sender(),
        profile: p.id.clone(),
    });
    bind_session(ctx, session, p.id);
    ctx.db.account_link().hash().delete(claim.hash);
    Ok(())
}

#[spacetimedb::reducer]
pub fn action(ctx: &ReducerContext, payload: String) -> Result<(), String> {
    if payload.len() > 16000 {
        return Err("request_too_large".into());
    }
    let v: Value = serde_json::from_str(&payload).map_err(|_| "invalid_json")?;
    let mut p = limited(ctx)?;
    let kind = v["type"].as_str().unwrap_or("");
    let target = string(&v, "target", 80)?;
    let enabled = v["enabled"].as_bool().unwrap_or(true);
    match kind {
        "profile" => {
            let age = v["age"].as_u64().ok_or("invalid_age")?;
            if !(18..=100).contains(&age) {
                return Err("adults_only".into());
            }
            p.name = string(&v, "name", 60)?;
            p.bio = string(&v, "bio", 1000)?;
            p.age = age as u8;
            p.language = language(v["language"].as_str().unwrap_or("lv"));
            let interests = v["interests"].as_array().ok_or("invalid_interests")?;
            if interests.len() > 12 {
                return Err("too_many_interests".into());
            }
            p.interests = interests
                .iter()
                .map(|s| {
                    s.as_str()
                        .filter(|s| s.chars().count() <= 40)
                        .map(str::to_string)
                        .ok_or("invalid_interest".to_string())
                })
                .collect::<Result<Vec<_>, _>>()?;
            ctx.db.profile().id().update(p);
        }
        "location" => {
            let source = string(&v, "source", 16)?;
            if !matches!(source.as_str(), "device" | "city" | "map") {
                return Err("invalid_location_source".into());
            }
            (p.lat, p.lng) = point(&v)?;
            p.band = (p.lat * 2.0).floor() as i32;
            let location = ProfileLocation {
                id: p.id.clone(),
                source,
                updated_at: now(ctx),
            };
            if ctx.db.profile_location().id().find(&p.id).is_some() {
                ctx.db.profile_location().id().update(location);
            } else {
                ctx.db.profile_location().insert(location);
            }
            ctx.db.profile().id().update(p);
        }
        "favorite" | "block" | "consent" => {
            if target == p.id || ctx.db.profile().id().find(&target).is_none() {
                return Err("profile_not_found".into());
            }
            let k = key(&p.id, &target, kind);
            ctx.db.edge().id().delete(&k);
            if enabled {
                ctx.db.edge().insert(Edge {
                    id: k,
                    owner: p.id.clone(),
                    target: target.clone(),
                    kind: kind.into(),
                });
            }
            if kind == "block" && enabled {
                ctx.db.edge().id().delete(key(&p.id, &target, "consent"));
                ctx.db.edge().id().delete(key(&target, &p.id, "consent"));
            }
        }
        "message" => {
            let other = ctx
                .db
                .profile()
                .id()
                .find(&target)
                .filter(|x| !x.suspended)
                .ok_or("profile_not_found")?;
            if other.id == p.id || blocked!(ctx, &p.id, &target) {
                return Err("conversation_unavailable".into());
            }
            let nonce = string(&v, "nonce", 80)?;
            if nonce.len() < 16
                || !nonce
                    .bytes()
                    .all(|x| x.is_ascii_alphanumeric() || x == b'-')
            {
                return Err("invalid_nonce".into());
            }
            let id = key(&p.id, &nonce, "message");
            if ctx.db.message().id().find(&id).is_some() {
                return Ok(());
            }
            let text = string(&v, "text", 4000)?;
            let media_id = string(&v, "mediaId", 80)?;
            let conversation_thread = thread(&p.id, &target);
            let mut first_media_share = false;
            if !media_id.is_empty() {
                let m = ctx
                    .db
                    .media_meta()
                    .id()
                    .find(&media_id)
                    .ok_or("media_not_found")?;
                if m.owner != p.id {
                    return Err("media_forbidden".into());
                }
                if m.private
                    && ctx
                        .db
                        .edge()
                        .id()
                        .find(key(&target, &p.id, "consent"))
                        .is_none()
                {
                    return Err("photo_consent_required".into());
                }
                if !m.private && !m.approved {
                    return Err("photo_pending_review".into());
                }
                first_media_share = m.private
                    && ctx
                        .db
                        .message()
                        .media_witness()
                        .filter((&media_id, &target, &conversation_thread, true))
                        .next()
                        .is_none();
            }
            let location = v["lat"].is_number() && v["lng"].is_number();
            let (lat, lng) = if location {
                let lat = v["lat"].as_f64().unwrap();
                let lng = v["lng"].as_f64().unwrap();
                coords(lat, lng)?;
                (lat, lng)
            } else {
                (0.0, 0.0)
            };
            if text.is_empty() && media_id.is_empty() && !location {
                return Err("empty_message".into());
            }
            let last = if !text.is_empty() {
                text.chars().take(100).collect::<String>()
            } else if location {
                "📍".into()
            } else {
                "📷".into()
            };
            let previous = ctx
                .db
                .conversation()
                .id()
                .find(key(&p.id, &target, "conversation"));
            let created_at = now(ctx).max(match &previous {
                Some(c) => c.last_at.checked_add(1).ok_or("history_limit")?,
                None => 0,
            });
            let history_ready = previous.as_ref().is_none_or(|c| c.history_ready);
            let mut history_tail = previous.as_ref().map(|c| c.history_tail).unwrap_or(0);
            let history_rank = if history_ready {
                history_tail = history_tail.checked_sub(1).ok_or("history_limit")?;
                history_tail
            } else {
                0
            };
            ctx.db.message().insert(Message {
                id,
                thread: conversation_thread,
                sender: p.id.clone(),
                recipient: target.clone(),
                text,
                media_id,
                location,
                lat,
                lng,
                created_at,
                history_rank,
                first_media_share,
            });
            for (owner, peer, incoming) in [(&p.id, &target, false), (&target, &p.id, true)] {
                let k = key(owner, peer, "conversation");
                let existing = ctx.db.conversation().id().find(&k);
                let c = Conversation {
                    id: k,
                    owner: owner.clone(),
                    target: peer.clone(),
                    unread: if incoming {
                        existing
                            .as_ref()
                            .map(|c| c.unread)
                            .unwrap_or(0)
                            .saturating_add(1)
                    } else {
                        0
                    },
                    last_text: last.clone(),
                    last_at: created_at,
                    history_tail,
                    history_ready,
                };
                if existing.is_some() {
                    ctx.db.conversation().id().update(c);
                } else {
                    ctx.db.conversation().insert(c);
                }
            }
        }
        "read" => {
            if let Some(mut c) =
                ctx.db
                    .conversation()
                    .id()
                    .find(key(&p.id, &target, "conversation"))
            {
                c.unread = 0;
                ctx.db.conversation().id().update(c);
            }
        }
        "report" => {
            if target == p.id || ctx.db.profile().id().find(&target).is_none() {
                return Err("profile_not_found".into());
            }
            let reason = string(&v, "reason", 2000)?;
            if reason.len() < 3 {
                return Err("reason_required".into());
            }
            ctx.db.report().insert(Report {
                id: ctx.new_uuid_v4().map_err(|_| "id_unavailable")?.to_string(),
                reporter: p.id,
                target,
                reason,
                open: true,
                created_at: now(ctx),
            });
        }
        "place" | "gathering" => {
            if ctx.db.listing().owner().filter(&p.id).count() >= 20 {
                return Err("listing_limit".into());
            }
            let title = string(&v, "title", 100)?;
            if title.is_empty() {
                return Err("title_required".into());
            }
            let (lat, lng) = point(&v)?;
            let starts_at = v["startsAt"].as_i64().unwrap_or(0);
            if kind == "gathering"
                && (starts_at < now(ctx) || starts_at > now(ctx) + 90 * 86_400_000)
            {
                return Err("invalid_event_time".into());
            }
            let id = ctx.new_uuid_v4().map_err(|_| "id_unavailable")?.to_string();
            ctx.db.listing().insert(Listing {
                id: id.clone(),
                owner: p.id.clone(),
                kind: kind.into(),
                title,
                description: string(&v, "description", 2000)?,
                lat,
                lng,
                band: (lat * 2.0).floor() as i32,
                starts_at,
            });
            if kind == "gathering" {
                ctx.db.attendance().insert(Attendance {
                    id: key(&id, &p.id, "join"),
                    listing: id,
                    member: p.id,
                });
            }
        }
        "join" => {
            let id = string(&v, "id", 80)?;
            let l = ctx.db.listing().id().find(&id).ok_or("listing_not_found")?;
            if l.kind != "gathering"
                || blocked!(ctx, &p.id, &l.owner)
                || ctx
                    .db
                    .profile()
                    .id()
                    .find(&l.owner)
                    .is_none_or(|host| host.suspended)
            {
                return Err("listing_unavailable".into());
            }
            let k = key(&id, &p.id, "join");
            ctx.db.attendance().id().delete(&k);
            if enabled {
                ctx.db.attendance().insert(Attendance {
                    id: k,
                    listing: id,
                    member: p.id,
                });
            }
        }
        "deleteListing" => {
            let id = string(&v, "id", 80)?;
            let l = ctx.db.listing().id().find(&id).ok_or("listing_not_found")?;
            if l.owner != p.id && !admin!(ctx) {
                return Err("forbidden".into());
            }
            delete_listing(ctx, &id);
        }
        "deleteMedia" => {
            let id = string(&v, "id", 80)?;
            let m = ctx
                .db
                .media_meta()
                .id()
                .find(&id)
                .ok_or("media_not_found")?;
            if m.owner != p.id && !admin!(ctx) {
                return Err("forbidden".into());
            }
            delete_media(ctx, &id);
        }
        "approveMedia" => {
            if !admin!(ctx) {
                return Err("forbidden".into());
            }
            let id = string(&v, "id", 80)?;
            let mut m = ctx
                .db
                .media_meta()
                .id()
                .find(&id)
                .ok_or("media_not_found")?;
            if m.private {
                return Err("private_photo".into());
            }
            m.pending = false;
            m.approved = v["approved"].as_bool().unwrap_or(false);
            ctx.db.media_meta().id().update(m);
        }
        "suspend" => {
            if !admin!(ctx) {
                return Err("forbidden".into());
            }
            let mut other = ctx
                .db
                .profile()
                .id()
                .find(&target)
                .ok_or("profile_not_found")?;
            other.suspended = enabled;
            ctx.db.profile().id().update(other);
        }
        "resolveReport" => {
            if !admin!(ctx) {
                return Err("forbidden".into());
            }
            let id = string(&v, "id", 80)?;
            let mut r = ctx.db.report().id().find(&id).ok_or("report_not_found")?;
            r.open = false;
            ctx.db.report().id().update(r);
        }
        "deleteAccount" => delete_profile(ctx, &p.id),
        _ => return Err("unknown_action".into()),
    }
    Ok(())
}

#[spacetimedb::reducer]
pub fn upload(
    ctx: &ReducerContext,
    owner: Identity,
    id: String,
    private: bool,
    bytes: Vec<u8>,
    thumbnail: Vec<u8>,
) -> Result<(), String> {
    if !ctx
        .db
        .config()
        .id()
        .find(0)
        .is_some_and(|c| c.uploader == ctx.sender())
    {
        return Err("upload_service_required".into());
    }
    let profile = ctx
        .db
        .binding()
        .identity()
        .find(owner)
        .and_then(|b| ctx.db.profile().id().find(b.profile))
        .filter(|p| !p.suspended)
        .ok_or("not_authenticated")?;
    let mut p = limited_profile(ctx, profile)?;
    if id.len() != 36
        || !id.bytes().all(|b| b.is_ascii_hexdigit() || b == b'-')
        || bytes.is_empty()
        || bytes.len() > 1_048_576
        || thumbnail.len() > 32768
    {
        return Err("invalid_image_size".into());
    }
    if ctx.db.media_meta().id().find(&id).is_some() {
        return Err("duplicate_media".into());
    }
    let owned: Vec<_> = ctx.db.media_meta().owner().filter(&p.id).collect();
    if owned.iter().filter(|m| m.private == private).count() >= if private { 30 } else { 10 } {
        return Err("photo_limit".into());
    }
    let day = now(ctx) / 86_400_000;
    if p.upload_day != day {
        p.upload_day = day;
        p.upload_bytes = 0;
    }
    p.upload_bytes += bytes.len() as u64;
    if p.upload_bytes > 20 * 1_048_576 {
        return Err("daily_upload_limit".into());
    }
    ctx.db.profile().id().update(p.clone());
    ctx.db.media_meta().insert(MediaMeta {
        id: id.clone(),
        owner: p.id,
        private,
        pending: !private,
        approved: false,
        created_at: now(ctx),
    });
    ctx.db.media_blob().insert(MediaBlob {
        id: id.clone(),
        bytes,
    });
    ctx.db.media_thumbnail().insert(MediaThumbnail {
        id,
        bytes: thumbnail,
    });
    Ok(())
}

#[spacetimedb::reducer]
pub fn backfill_history(ctx: &ReducerContext, a: String, b: String) -> Result<(), String> {
    if ctx
        .db
        .config()
        .id()
        .find(0)
        .is_none_or(|c| c.owner != ctx.sender())
    {
        return Err("forbidden".into());
    }
    let mut left = ctx
        .db
        .conversation()
        .id()
        .find(key(&a, &b, "conversation"))
        .ok_or("conversation_unavailable")?;
    let mut right = ctx
        .db
        .conversation()
        .id()
        .find(key(&b, &a, "conversation"))
        .ok_or("conversation_unavailable")?;
    if a == b
        || left.history_tail != right.history_tail
        || left.history_ready != right.history_ready
        || left.last_at != right.last_at
    {
        return Err("history_index_inconsistent".into());
    }
    if left.history_ready {
        return Ok(());
    }
    // Legacy migration may scan this thread; at most 198 message and two conversation records change.
    let mut rows: Vec<_> = ctx.db.message().thread().filter(&thread(&a, &b)).collect();
    rows.sort_by_key(|m| m.created_at);
    if rows
        .windows(2)
        .any(|pair| pair[0].created_at == pair[1].created_at)
    {
        return Err("history_timestamp_collision".into());
    }
    if rows.last().is_none_or(|m| m.created_at != left.last_at) {
        return Err("history_index_inconsistent".into());
    }
    let completed = usize::try_from(-i128::from(left.history_tail))
        .map_err(|_| "history_index_inconsistent")?;
    if completed > rows.len() {
        return Err("history_index_inconsistent".into());
    }
    for (i, m) in rows.iter().enumerate() {
        let expected = if i < completed { -(i as i128 + 1) } else { 0 };
        if i128::from(m.history_rank) != expected {
            return Err("history_index_inconsistent".into());
        }
    }
    let ready = rows.len() - completed <= 198;
    for mut m in rows.into_iter().skip(completed).take(198) {
        left.history_tail = left.history_tail.checked_sub(1).ok_or("history_limit")?;
        m.history_rank = left.history_tail;
        if let Some(media) = ctx
            .db
            .media_meta()
            .id()
            .find(&m.media_id)
            .filter(|media| media.private)
        {
            if media.owner != m.sender {
                return Err("history_media_inconsistent".into());
            }
            if !m.first_media_share {
                m.first_media_share = ctx
                    .db
                    .message()
                    .media_witness()
                    .filter((&m.media_id, &m.recipient, &m.thread, true))
                    .next()
                    .is_none();
            }
        }
        ctx.db.message().id().update(m);
    }
    left.history_ready = ready;
    right.history_tail = left.history_tail;
    right.history_ready = ready;
    ctx.db.conversation().id().update(left);
    ctx.db.conversation().id().update(right);
    Ok(())
}

fn delete_media(ctx: &ReducerContext, id: &str) {
    ctx.db.media_thumbnail().id().delete(id.to_string());
    ctx.db.media_blob().id().delete(id.to_string());
    ctx.db.media_meta().id().delete(id.to_string());
}
fn delete_listing(ctx: &ReducerContext, id: &str) {
    for a in ctx.db.attendance().listing().filter(id) {
        ctx.db.attendance().id().delete(a.id);
    }
    ctx.db.listing().id().delete(id.to_string());
}
fn delete_profile(ctx: &ReducerContext, id: &str) {
    ctx.db.profile_location().id().delete(id.to_string());
    for a in ctx.db.account_identity().profile().filter(id) {
        ctx.db.account_identity().identity().delete(a.identity);
    }
    for b in ctx.db.binding().profile().filter(id) {
        ctx.db.binding().identity().delete(b.identity);
        ctx.db.session_expiration().identity().delete(b.identity);
        ctx.db.selection().identity().delete(b.identity);
    }
    for e in ctx
        .db
        .edge()
        .owner()
        .filter(id)
        .chain(ctx.db.edge().target().filter(id))
    {
        ctx.db.edge().id().delete(e.id);
    }
    for m in ctx.db.media_meta().owner().filter(id) {
        delete_media(ctx, &m.id);
    }
    for m in ctx
        .db
        .message()
        .sender()
        .filter(id)
        .chain(ctx.db.message().recipient().filter(id))
    {
        ctx.db.message().id().delete(m.id);
    }
    for c in ctx.db.conversation().owner().filter(id) {
        ctx.db
            .conversation()
            .id()
            .delete(key(&c.target, id, "conversation"));
        ctx.db.conversation().id().delete(c.id);
    }
    for l in ctx.db.listing().owner().filter(id) {
        delete_listing(ctx, &l.id);
    }
    for a in ctx.db.attendance().member().filter(id) {
        ctx.db.attendance().id().delete(a.id);
    }
    for r in ctx
        .db
        .report()
        .reporter()
        .filter(id)
        .chain(ctx.db.report().target().filter(id))
    {
        ctx.db.report().id().delete(r.id);
    }
    for a in ctx.db.account_link().profile().filter(id) {
        ctx.db.account_link().hash().delete(a.hash);
    }
    ctx.db.profile().id().delete(id.to_string());
}

#[spacetimedb::reducer]
pub fn cleanup(ctx: &ReducerContext, _job: CleanupSchedule) -> Result<(), String> {
    if !ctx.sender_auth().is_internal() {
        return Err("forbidden".into());
    }
    for l in ctx
        .db
        .account_link()
        .iter()
        .filter(|l| l.expires < now(ctx))
    {
        ctx.db.account_link().hash().delete(l.hash);
    }
    // Atomic uploads have no partial bytes. Unsent private uploads expire after a day.
    for m in ctx
        .db
        .media_meta()
        .iter()
        .filter(|m| m.private && m.created_at < now(ctx) - 86_400_000)
    {
        if !ctx
            .db
            .message()
            .sender()
            .filter(&m.owner)
            .any(|x| x.media_id == m.id)
        {
            delete_media(ctx, &m.id);
        }
    }
    for p in ctx
        .db
        .profile()
        .iter()
        .filter(|p| !p.account && p.last_seen < now(ctx) - 30 * 86_400_000)
    {
        delete_profile(ctx, &p.id);
    }
    Ok(())
}

fn profile_json(ctx: &ViewContext, p: &Profile, own: bool) -> Value {
    let photos: Vec<_> = ctx
        .db
        .media_meta()
        .owner()
        .filter(&p.id)
        .filter(|m| !m.private && (own || m.approved))
        .map(|m| m.id)
        .collect();
    let location = ctx.db.profile_location().id().find(&p.id);
    let mut profile = json!({"id":p.id,"name":p.name,"age":p.age,"bio":p.bio,"interests":p.interests,"language":p.language,"lat":p.lat,"lng":p.lng,"lastSeen":p.last_seen,"photos":photos,"account":p.account,"locationSet":location.is_some()});
    if own {
        profile["locationSource"] =
            json!(location.as_ref().map(|l| l.source.as_str()).unwrap_or(""));
        profile["locationUpdatedAt"] = json!(location.map(|l| l.updated_at).unwrap_or(0));
    }
    profile
}
fn visible(ctx: &ViewContext, me: &str, p: &Profile) -> bool {
    !p.suspended && !blocked!(ctx, me, &p.id)
}
fn consent(ctx: &ViewContext, owner: &str, target: &str) -> bool {
    ctx.db
        .edge()
        .id()
        .find(key(owner, target, "consent"))
        .is_some()
}
fn media_allowed(ctx: &ViewContext, p: &Profile, m: &MediaMeta) -> bool {
    if m.owner == p.id {
        return true;
    }
    let Some(owner) = ctx
        .db
        .profile()
        .id()
        .find(&m.owner)
        .filter(|o| visible(ctx, &p.id, o))
    else {
        return false;
    };
    if !m.private {
        return m.approved || admin!(ctx);
    }
    if !consent(ctx, &p.id, &owner.id) {
        return false;
    }
    let conversation_thread = thread(&p.id, &owner.id);
    if ctx
        .db
        .conversation()
        .id()
        .find(key(&p.id, &owner.id, "conversation"))
        .is_some_and(|c| c.history_ready)
    {
        ctx.db
            .message()
            .media_witness()
            .filter((&m.id, &p.id, &conversation_thread, true))
            .next()
            .is_some()
    } else {
        ctx.db
            .message()
            .thread()
            .filter(&conversation_thread)
            .any(|msg| msg.media_id == m.id && msg.recipient == p.id)
    }
}

fn first_history_rank(tail: i64, before: i64, mut timestamp: impl FnMut(i64) -> i64) -> i64 {
    if before == 0 {
        return tail;
    }
    let (mut low, mut high) = (i128::from(tail), 0i128);
    while low < high {
        let mid = low + (high - low) / 2;
        if timestamp(mid as i64) < before {
            high = mid;
        } else {
            low = mid + 1;
        }
    }
    low as i64
}

fn history_page(ctx: &ViewContext, a: &str, b: &str, before: i64) -> Vec<Message> {
    let conversation_thread = thread(a, b);
    if let Some(c) = ctx
        .db
        .conversation()
        .id()
        .find(key(a, b, "conversation"))
        .filter(|c| c.history_ready)
    {
        assert!(c.history_tail < 0, "history_index_inconsistent");
        let start = first_history_rank(c.history_tail, before, |rank| {
            ctx.db
                .message()
                .history_order()
                .filter((&conversation_thread, rank))
                .next()
                .expect("history_index_inconsistent")
                .created_at
        });
        if start == 0 {
            return vec![];
        }
        let end = (i128::from(start) + 49).min(-1) as i64;
        // The host eagerly materializes ranges, so bound the numeric keys rather than taking an open range.
        let mut rows: Vec<_> = ctx
            .db
            .message()
            .history_order()
            .filter((&conversation_thread, start..=end))
            .collect();
        assert_eq!(
            rows.len() as i128,
            i128::from(end) - i128::from(start) + 1,
            "history_index_inconsistent"
        );
        rows.reverse();
        rows
    } else {
        let mut rows: Vec<_> = ctx
            .db
            .message()
            .thread()
            .filter(&conversation_thread)
            .filter(|m| before == 0 || m.created_at < before)
            .collect();
        rows.sort_by_key(|m| std::cmp::Reverse(m.created_at));
        rows.truncate(50);
        rows.reverse();
        rows
    }
}

#[derive(SpacetimeType)]
pub struct Snapshot {
    id: String,
    json: String,
}
#[spacetimedb::view(accessor = snapshot, public, primary_key = id)]
pub fn snapshot(ctx: &ViewContext) -> Vec<Snapshot> {
    let Some(p) = me!(ctx) else {
        return vec![];
    };
    let s = ctx
        .db
        .selection()
        .identity()
        .find(ctx.sender())
        .unwrap_or(Selection {
            identity: ctx.sender(),
            west: 23.8,
            south: 56.8,
            east: 24.4,
            north: 57.1,
            conversation: String::new(),
            before: 0,
            media: String::new(),
            thumbnail: false,
        });
    let in_bounds =
        |lat: f64, lng: f64| lat >= s.south && lat <= s.north && lng >= s.west && lng <= s.east;
    let mut profiles = vec![];
    let mut places = vec![];
    let mut gatherings = vec![];
    for band in
        ((s.south * 2.0).floor() as i32).max(111)..=((s.north * 2.0).floor() as i32).min(116)
    {
        for other in ctx.db.profile().band().filter(band) {
            if profiles.len() < 200
                && other.id != p.id
                && in_bounds(other.lat, other.lng)
                && visible(ctx, &p.id, &other)
                && !other.name.is_empty()
                && ctx.db.profile_location().id().find(&other.id).is_some()
            {
                profiles.push(profile_json(ctx, &other, false));
            }
        }
        for l in ctx.db.listing().band().filter(band) {
            if places.len() + gatherings.len() >= 200
                || !in_bounds(l.lat, l.lng)
                || blocked!(ctx, &p.id, &l.owner)
                || ctx
                    .db
                    .profile()
                    .id()
                    .find(&l.owner)
                    .is_none_or(|x| x.suspended)
            {
                continue;
            }
            let v = json!({"id":l.id,"owner":l.owner,"title":l.title,"description":l.description,"lat":l.lat,"lng":l.lng,"startsAt":l.starts_at,"joined":ctx.db.attendance().id().find(key(&l.id,&p.id,"join")).is_some(),"memberCount":ctx.db.attendance().listing().filter(&l.id).count()});
            if l.kind == "place" {
                places.push(v);
            } else {
                gatherings.push(v);
            }
        }
    }
    let mut conversations = vec![];
    for c in ctx.db.conversation().owner().filter(&p.id) {
        if let Some(other) = ctx
            .db
            .profile()
            .id()
            .find(&c.target)
            .filter(|o| visible(ctx, &p.id, o))
        {
            conversations.push(json!({"id":other.id,"profile":profile_json(ctx,&other,false),"unread":c.unread,"lastMessage":c.last_text,"lastAt":c.last_at,"photoConsent":consent(ctx,&other.id,&p.id),"myPhotoConsent":consent(ctx,&p.id,&other.id)}));
        }
    }
    conversations.sort_by_key(|c| std::cmp::Reverse(c["lastAt"].as_i64().unwrap_or(0)));
    conversations.truncate(100);
    let mut messages = vec![];
    let conversation_profile = ctx
        .db
        .profile()
        .id()
        .find(&s.conversation)
        .filter(|o| visible(ctx, &p.id, o));
    if let Some(other) = &conversation_profile {
        for m in history_page(ctx, &p.id, &other.id, s.before) {
            let media = ctx
                .db
                .media_meta()
                .id()
                .find(&m.media_id)
                .filter(|m| media_allowed(ctx, &p, m));
            messages.push(json!({"id":m.id,"sender":m.sender,"recipient":m.recipient,"text":m.text,"mediaId":media.map(|m|m.id).unwrap_or_default(),"lat":if m.location{Some(m.lat)}else{None},"lng":if m.location{Some(m.lng)}else{None},"createdAt":m.created_at}));
        }
    }
    let edges: Vec<_> = ctx.db.edge().owner().filter(&p.id).collect();
    let favorites: Vec<_> = edges
        .iter()
        .filter(|e| e.kind == "favorite")
        .map(|e| e.target.clone())
        .collect();
    let blocked:Vec<_>=edges.iter().filter(|e|e.kind=="block").map(|e|json!({"id":e.target,"name":ctx.db.profile().id().find(&e.target).map(|p|p.name).unwrap_or_default()})).collect();
    let own_media: Vec<_> = ctx
        .db
        .media_meta()
        .owner()
        .filter(&p.id)
        .map(|m| json!({"id":m.id,"private":m.private,"pending":m.pending,"approved":m.approved}))
        .collect();
    let is_admin = admin!(ctx);
    let reports: Vec<_> = if is_admin {
        ctx.db.report().open().filter(true).take(200).map(|r|json!({"id":r.id,"reporter":r.reporter,"target":r.target,"reason":r.reason,"createdAt":r.created_at})).collect()
    } else {
        vec![]
    };
    let pending: Vec<_> = if is_admin {
        ctx.db
            .media_meta()
            .pending()
            .filter(true)
            .take(100)
            .map(|m| json!({"id":m.id,"owner":m.owner,"createdAt":m.created_at}))
            .collect()
    } else {
        vec![]
    };
    vec![Snapshot{id:"self".into(),json:json!({"me":profile_json(ctx,&p,true),"profiles":profiles,"conversations":conversations,"messages":messages,"conversationProfile":conversation_profile.as_ref().map(|o|profile_json(ctx,o,false)),"photoConsent":conversation_profile.as_ref().is_some_and(|o|consent(ctx,&o.id,&p.id)),"myPhotoConsent":conversation_profile.as_ref().is_some_and(|o|consent(ctx,&p.id,&o.id)),"places":places,"gatherings":gatherings,"favorites":favorites,"blocked":blocked,"reports":reports,"pendingMedia":pending,"ownMedia":own_media,"admin":is_admin}).to_string()}]
}

#[derive(SpacetimeType)]
pub struct AuthorizedMedia {
    id: String,
    bytes: Vec<u8>,
}
#[spacetimedb::view(accessor = authorized_media, public, primary_key = id)]
pub fn authorized_media(ctx: &ViewContext) -> Vec<AuthorizedMedia> {
    let Some(p) = me!(ctx) else {
        return vec![];
    };
    let Some(s) = ctx.db.selection().identity().find(ctx.sender()) else {
        return vec![];
    };
    let Some(m) = ctx
        .db
        .media_meta()
        .id()
        .find(&s.media)
        .filter(|m| media_allowed(ctx, &p, m))
    else {
        return vec![];
    };
    if s.thumbnail {
        ctx.db
            .media_thumbnail()
            .id()
            .find(m.id)
            .map(|b| AuthorizedMedia {
                id: b.id,
                bytes: b.bytes,
            })
            .into_iter()
            .collect()
    } else {
        ctx.db
            .media_blob()
            .id()
            .find(m.id)
            .map(|b| AuthorizedMedia {
                id: b.id,
                bytes: b.bytes,
            })
            .into_iter()
            .collect()
    }
}

#[cfg(test)]
mod history_tests {
    use super::first_history_rank;

    #[test]
    fn timestamp_cutoffs_preserve_ties_and_gaps() {
        let times = [30, 20, 20, 10];
        for (before, expected) in [
            (0, -4),
            (31, -4),
            (30, -3),
            (21, -3),
            (20, -1),
            (11, -1),
            (10, 0),
            (i64::MIN, 0),
            (i64::MAX, -4),
        ] {
            let mut probes = 0;
            let result = first_history_rank(-4, before, |rank| {
                probes += 1;
                times[(rank + 4) as usize]
            });
            assert_eq!(result, expected, "cutoff {before}");
            assert!(probes <= 3);
        }
    }

    #[test]
    fn full_rank_domain_needs_at_most_64_point_reads() {
        for (before, expected) in [(i64::MIN, 0), (-1, 0), (1, 0), (i64::MAX, i64::MIN + 2)] {
            let mut probes = 0;
            assert_eq!(
                first_history_rank(i64::MIN, before, |rank| {
                    probes += 1;
                    rank.saturating_neg()
                }),
                expected
            );
            assert!(probes <= 64);
        }
    }
}
