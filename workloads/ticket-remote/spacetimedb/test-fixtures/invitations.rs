// Only appended to a disposable module copy by tests/test_invitations.py.
use invitations::*;
use command::ticketremote_command_receipt;

#[spacetimedb::table(accessor = fixture_auth)]
pub struct FixtureAuth {
    #[primary_key] identity: Identity,
    payload: String,
}
#[spacetimedb::reducer]
pub fn fixture_bind(ctx: &ReducerContext, kind: String, actor: String, session: String) -> Result<(), String> {
    let payload = match kind.as_str() {
        "service" => serde_json::json!({"iss":SERVICE_OIDC_ISSUER,"aud":SERVICE_OIDC_AUDIENCE,
            "sub":SERVICE_OIDC_SUBJECT,"roles":[SERVICE_ROLE]}),
        "guest" => serde_json::json!({"iss":SERVICE_OIDC_ISSUER,"aud":SERVICE_OIDC_AUDIENCE,
            "sub":format!("guest:{actor}:{session}"),"roles":["ticketremote_guest_proxy"],"invitation_id":actor,"trial_session_id":session}),
        "member" => serde_json::json!({"iss":SERVICE_OIDC_ISSUER,"aud":SERVICE_OIDC_AUDIENCE,
            "sub":format!("member:{actor}"),"roles":[MEMBER_PROXY_ROLE],"email":actor,"email_verified":true}),
        _ => serde_json::json!({}),
    };
    let row = FixtureAuth { identity: ctx.sender(), payload: payload.to_string() };
    if ctx.db.fixture_auth().identity().find(ctx.sender()).is_some() { ctx.db.fixture_auth().identity().update(row); }
    else { ctx.db.fixture_auth().insert(row); }
    if kind == "guest" { invitations::connect_guest(ctx)?; }
    if kind == "member" { upsert_member_identity(ctx, DEFAULT_TICKET_ID, &actor, &now(ctx)); }
    Ok(())
}
#[spacetimedb::reducer]
pub fn fixture_age_invitation(ctx: &ReducerContext, invitation: String) {
    let mut row = ctx.db.ticketremote_invitation().id().find(invitation).unwrap();
    row.expiresAt = add_ms(&now(ctx), -1);
    ctx.db.ticketremote_invitation().id().update(row);
}
#[spacetimedb::reducer]
pub fn fixture_reserve_action(ctx: &ReducerContext, command: String, operation: String, rollback: bool) -> Result<(), String> {
    let actor = invitations::viewer_actor(ctx, DEFAULT_TICKET_ID)?;
    invitations::reserve_action(ctx, DEFAULT_TICKET_ID, "pixel", &command, &actor, &operation)?;
    if rollback { return Err("fixture_rollback".into()); }
    Ok(())
}
#[spacetimedb::reducer]
pub fn fixture_settle_action(ctx: &ReducerContext, command: String, succeeded: bool, provenFailure: bool) -> Result<(), String> {
    require_service(ctx)?;
    invitations::settle_action(ctx, DEFAULT_TICKET_ID, &command, succeeded, provenFailure);
    Ok(())
}
#[spacetimedb::reducer]
pub fn fixture_deactivate(ctx: &ReducerContext, email: String) -> Result<(), String> {
    require_service(ctx)?;
    deactivate_member_row(ctx, DEFAULT_TICKET_ID, &email, &now(ctx));
    Ok(())
}
#[spacetimedb::reducer]
pub fn fixture_manual_member(ctx: &ReducerContext, email: String) -> Result<(), String> {
    require_service(ctx)?;
    authorize_and_upsert_member(ctx, DEFAULT_TICKET_ID, "user@example.invalid", &email, "member", &now(ctx))
}
#[spacetimedb::reducer]
pub fn fixture_command(ctx: &ReducerContext, id: String, operation: String) -> Result<(), String> {
    command::ticketremote_member_command(ctx, 2, DEFAULT_TICKET_ID.into(), "pixel".into(), id,
        operation, "pc-fixture:1".into(), now(ctx), r#"{"source":"browser_button","reason":"user_request"}"#.into())
}
#[spacetimedb::reducer]
pub fn fixture_no_guest_members(ctx: &ReducerContext) {
    assert!(!ctx.db.ticketremote_ticket_member().iter().any(|row| row.email.starts_with("guest:")));
}

#[spacetimedb::reducer]
pub fn fixture_retired_receipt(ctx: &ReducerContext, id: String, operation: String, issued: String) -> Result<(), String> {
    let actor = invitations::result_actor(ctx, DEFAULT_TICKET_ID)?;
    let payload = serde_json::json!({"source":"browser_button","reason":"user_request"});
    let canonical = serde_json::json!([operation, "pc-fixture:1", issued, payload]).to_string();
    ctx.db.ticketremote_command_receipt().insert(command::TicketremoteCommandReceipt {
        id: ticket_action_v3_row_id(DEFAULT_TICKET_ID, "pixel", &id), ticketId: DEFAULT_TICKET_ID.into(),
        backendId: "pixel".into(), commandId: id.clone(), requestedEmail: actor,
        fingerprint: format!("{:x}", Sha256::digest(canonical.as_bytes())), createdAt: issued,
        expiresAt: add_ms(&now(ctx), HISTORY_TTL_MS), statisticsKind: None, statisticsSucceeded: false,
    });
    let action = ticket_action_v3_upsert_pending(ctx, DEFAULT_TICKET_ID, "pixel", &id, &operation, "historical", &now(ctx));
    ticket_action_v3_finish_without_command(ctx, action, "ticket_view_switch_unavailable", &now(ctx));
    Ok(())
}
#[spacetimedb::reducer]
pub fn fixture_no_retired_effect(ctx: &ReducerContext, id: String) {
    let row = ticket_action_v3_row_id(DEFAULT_TICKET_ID, "pixel", &id);
    assert!(ctx.db.ticketremote_command_receipt().id().find(&row).is_none());
    assert!(ctx.db.ticketremote_ticket_action_v3().id().find(&row).is_none());
    assert!(ctx.db.ticketremote_invitation_action().id().find(&row).is_none());
    assert!(!ctx.db.ticketremote_ticket_action_v3_queued_intent().iter().any(|v| v.actionId == id));
    assert!(ctx.db.ticketremote_stream_command().id().find(ticket_action_v3_command_id(DEFAULT_TICKET_ID, "pixel", &id)).is_none());
}

#[spacetimedb::reducer]
pub fn fixture_execution(ctx: &ReducerContext, id: String, target: String) -> Result<(), String> {
    let actor = invitations::result_actor(ctx, DEFAULT_TICKET_ID)?;
    request_ticket_action_v3_impl(ctx, 3, DEFAULT_TICKET_ID, "pixel", &id, &target,
        "browser_button", "user_request", "", "pc-fixture:1", "", &actor, &now(ctx))
}

#[spacetimedb::reducer]
pub fn fixture_limit_event(ctx: &ReducerContext, email: String, id: String, ageMillis: i64) -> Result<(), String> {
    require_service(ctx)?;
    assert!(admit_member_limit_event(ctx, DEFAULT_TICKET_ID, &email, "registration", &id, &add_ms(&now(ctx), -ageMillis))?.allowed);
    Ok(())
}

#[spacetimedb::reducer]
pub fn fixture_code_request(ctx: &ReducerContext, id: String, session: String) -> Result<(), String> {
    let clock = now(ctx);
    upsert_row!(ctx, ticketremote_phone_control_state, TicketremotePhoneControlState {
        id: phone_row_id(DEFAULT_TICKET_ID, "pixel"), ticketId: DEFAULT_TICKET_ID.into(), backendId: "pixel".into(),
        sessionId: "pc-fixture".into(), sessionGeneration: 1, contextRevision: "pc-fixture:1".into(),
        observationSequence: 1, view: "unactivated_detail".into(), ready: true, busy: false,
        reason: "fixture".into(), leftBasisPoints: 100, topBasisPoints: 100, rightBasisPoints: 5000,
        bottomBasisPoints: 2000, observedAt: clock.clone(), expiresAt: add_ms(&clock, 3000),
        updatedAt: clock.clone(), clockAt: clock.clone(),
    });
    command::ticketremote_member_command(ctx, 2, DEFAULT_TICKET_ID.into(), "pixel".into(), id,
        "control_code".into(), "pc-fixture:1".into(), clock,
        serde_json::json!({"sessionId": session, "digits": "73142658"}).to_string())
}

#[spacetimedb::reducer]
pub fn fixture_spend_trial(ctx: &ReducerContext, id: String, expireDelivery: bool) -> Result<(), String> {
    require_service(ctx)?;
    let mut row = ctx.db.ticketremote_invitation().id().find(id).unwrap();
    row.streamUsedMs = row.streamAllowanceMs;
    if expireDelivery { row.resultDeliveryUntilMs = ctx.timestamp.to_micros_since_unix_epoch() / 1000 - 1; }
    ctx.db.ticketremote_invitation().id().update(row);
    Ok(())
}

#[spacetimedb::reducer]
pub fn fixture_ack_rollback(ctx: &ReducerContext, id: String, session: String, epoch: String, sequence: String) -> Result<(), String> {
    let revision = format!("{epoch}:{sequence}");
    ticketremote_member_confirm_control_code_browser_capture(ctx, DEFAULT_TICKET_ID.into(), "pixel".into(),
        session, id, epoch, sequence, revision, "browser_capture_confirmed".into())?;
    Err("fixture_ack_rollback".into())
}

#[spacetimedb::reducer]
pub fn fixture_assert_capture(ctx: &ReducerContext, id: String, expiry: String, epoch: i64, sequence: i64) -> Result<(), String> {
    require_service(ctx)?;
    let owner = ctx.db.ticketremote_control_code_owner().id().find(&id).unwrap();
    assert_eq!(parse_time_ms(&owner.expiresAt), parse_time_ms(&expiry));
    let command = ctx.db.ticketremote_stream_command().id().find(format!("{id}:control_code_browser_capture")).unwrap();
    let payload: serde_json::Value = serde_json::from_str(&command.payloadJson).unwrap();
    assert_eq!(payload["candidateFrameEpoch"], epoch);
    assert_eq!(payload["candidateFrameSequence"], sequence);
    Ok(())
}

#[spacetimedb::reducer]
pub fn fixture_expire_code_owner(ctx: &ReducerContext, id: String) -> Result<(), String> {
    require_service(ctx)?;
    let mut owner = ctx.db.ticketremote_control_code_owner().id().find(id).unwrap();
    owner.expiresAt = add_ms(&now(ctx), -1);
    ctx.db.ticketremote_control_code_owner().id().update(owner);
    Ok(())
}

#[spacetimedb::reducer]
pub fn fixture_limit_history(ctx: &ReducerContext, email: String, kind: String, id: String, ageMillis: i64) -> Result<(), String> {
    require_service(ctx)?;
    let clock = now(ctx);
    ctx.db.ticketremote_member_limit_event().insert(TicketremoteMemberLimitEvent {
        id: member_limit_event_id(DEFAULT_TICKET_ID, &email, &kind, &id), ticketId: DEFAULT_TICKET_ID.into(),
        email: email.clone(), ownerPublicId: account_public_id(&email), kind, correlationId: id,
        counted: true, enforcementMode: "enforced".into(), admittedAt: add_ms(&clock, -ageMillis),
        updatedAt: clock.clone(), expiresAt: add_ms(&clock, MEMBER_LIMIT_EVENT_TTL_MS),
    });
    Ok(())
}
#[spacetimedb::reducer]
pub fn fixture_limit_admission(ctx: &ReducerContext, email: String, kind: String, id: String, allowed: bool, retryMillis: i64) -> Result<(), String> {
    require_service(ctx)?;
    let result = admit_member_limit_event(ctx, DEFAULT_TICKET_ID, &email, &kind, &id, &add_ms(&now(ctx), retryMillis))?;
    assert_eq!(result.allowed, allowed);
    Ok(())
}

#[spacetimedb::table(accessor = fixture_ledger_snapshot)]
pub struct FixtureLedgerSnapshot { #[primary_key] pub id: String, pub rowsJson: String }
#[spacetimedb::reducer]
pub fn fixture_snapshot_limits(ctx: &ReducerContext, compare: bool) -> Result<(), String> {
    require_service(ctx)?;
    let mut rows: Vec<_> = ctx.db.ticketremote_member_limit_event().iter().map(|v|
        serde_json::json!([v.id,v.ticketId,v.email,v.ownerPublicId,v.kind,v.correlationId,v.counted,v.enforcementMode,v.admittedAt,v.updatedAt,v.expiresAt])).collect();
    rows.sort_by_key(|v| v[0].as_str().unwrap().to_string());
    let json = serde_json::to_string(&rows).unwrap();
    if compare { assert_eq!(ctx.db.fixture_ledger_snapshot().id().find("limits".to_string()).unwrap().rowsJson, json); }
    else {
        ctx.db.fixture_ledger_snapshot().id().delete("limits".to_string());
        ctx.db.fixture_ledger_snapshot().insert(FixtureLedgerSnapshot { id: "limits".into(), rowsJson: json });
    }
    Ok(())
}
#[spacetimedb::reducer]
pub fn fixture_finish_open(ctx: &ReducerContext, id: String, dispatched: bool) -> Result<(), String> {
    require_service(ctx)?;
    let row = ctx.db.ticketremote_ticket_action_v3().id().find(ticket_action_v3_row_id(DEFAULT_TICKET_ID,"pixel",&id)).unwrap();
    let command_id = ticket_action_v3_command_id(DEFAULT_TICKET_ID,"pixel",&id);
    assert_eq!(ctx.db.ticketremote_stream_command().id().find(&command_id).is_some(), dispatched);
    if dispatched {
        ctx.db.ticketremote_ticket_action_v3().id().update(TicketremoteTicketActionV3 { status: "succeeded".into(), ..row });
        ctx.db.ticketremote_stream_command().id().delete(command_id);
        promote_ticket_action_v3_queue(ctx, DEFAULT_TICKET_ID, "pixel", &now(ctx));
    } else { assert_eq!(row.reason, "opening_window_limit"); }
    Ok(())
}

#[spacetimedb::reducer]
pub fn fixture_retire_command(ctx: &ReducerContext, id: String) -> Result<(), String> {
    require_service(ctx)?;
    let row_id = ticket_action_v3_row_id(DEFAULT_TICKET_ID, "pixel", &id);
    ctx.db.ticketremote_command_receipt().id().delete(&row_id);
    ctx.db.ticketremote_ticket_action_v3().id().delete(&row_id);
    assert!(ctx.db.ticketremote_stream_command().id().find(ticket_action_v3_command_id(DEFAULT_TICKET_ID, "pixel", &id)).is_none());
    Ok(())
}
