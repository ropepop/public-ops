//! These checks exercise an actual service process. Set TICKET_REMOTE_TEST_BINARY
//! to either the retained Go executable or the Rust candidate; both use identical
//! loopback-only dependencies and independently signed synthetic session cookies.
use axum::{
    Router,
    body::{Body, to_bytes},
    extract::State,
    http::{Request, StatusCode},
    response::{IntoResponse, Response},
    routing::any,
};
use base64::{Engine, engine::general_purpose::URL_SAFE_NO_PAD};
use hmac::{Hmac, Mac};
use serde_json::{Value, json};
use sha2::Sha256;
use std::{
    os::unix::fs::PermissionsExt,
    process::{Child, Command, Stdio},
    sync::{Arc, Mutex},
    time::{Duration, SystemTime, UNIX_EPOCH},
};
use tokio::net::TcpListener;

const KEY: &str = "synthetic-contract-session-key-not-a-real-secret";
const SIDECAR_TOKEN: &str = "synthetic-contract-sidecar-token-not-a-real-secret";
const OWNER: &str = "owner@example.test";
const MEMBER: &str = "member@example.test";

#[derive(Clone)]
struct Fixture {
    snapshot: Arc<Mutex<Value>>,
    calls: Arc<Mutex<Vec<(String, Value)>>>,
}

async fn sidecar(State(f): State<Fixture>, req: Request<Body>) -> Response {
    assert_eq!(
        req.headers().get("authorization").unwrap(),
        &format!("Bearer {SIDECAR_TOKEN}")
    );
    let path = req.uri().path().to_owned();
    let body = to_bytes(req.into_body(), 65537).await.unwrap();
    let value = if body.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&body).unwrap()
    };
    f.calls.lock().unwrap().push((path.clone(), value));
    match path.as_str() {
        "/snapshot" => axum::Json(f.snapshot.lock().unwrap().clone()).into_response(),
        "/internal/v1/stream-control/events" => Response::builder()
            .header("content-type", "application/x-ndjson")
            .body(Body::from_stream(futures_util::stream::pending::<
                Result<String, std::io::Error>,
            >()))
            .unwrap(),
        "/internal/v1/member-token" => axum::Json(
            json!({"token":"synthetic-member-database-token", "expiresAt":"2099-01-01T00:00:00Z"}),
        )
        .into_response(),
        p if p.starts_with("/internal/v1/reducers/") => {
            axum::Json(json!({"ok":true})).into_response()
        }
        _ => StatusCode::NOT_FOUND.into_response(),
    }
}

struct Process(Child);
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

fn signed_session(email: &str, version: u32, expires: i64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let payload = URL_SAFE_NO_PAD.encode(serde_json::to_vec(&json!({"email":email,"subject":"synthetic-subject","emailVerified":true,"ver":version,"iat":now-60,"exp":expires})).unwrap());
    let mut hmac = Hmac::<Sha256>::new_from_slice(KEY.as_bytes()).unwrap();
    hmac.update(payload.as_bytes());
    format!(
        "trsess1.{payload}.{}",
        URL_SAFE_NO_PAD.encode(hmac.finalize().into_bytes())
    )
}

#[tokio::test]
async fn process_auth_routes_and_membership_contract() {
    let binary = std::env::var("TICKET_REMOTE_TEST_BINARY")
        .expect("set TICKET_REMOTE_TEST_BINARY to the Go baseline or native candidate");
    let temp = tempfile::tempdir().unwrap();
    let token_file = temp.path().join("sidecar-token");
    std::fs::write(&token_file, SIDECAR_TOKEN).unwrap();
    std::fs::set_permissions(&token_file, std::fs::Permissions::from_mode(0o600)).unwrap();
    let fixture = Fixture {
        snapshot: Arc::new(Mutex::new(json!({
            "ticket":{"id":"contract","displayName":"Contract fixture","updatedAt":"2026-01-01T00:00:00Z"},
            "members":[{"email":OWNER,"role":"owner","active":true,"publicId":"OWNR","accountScopeId":"scope-owner"},{"email":MEMBER,"role":"member","active":true,"publicId":"MEMB","accountScopeId":"scope-member"}],
            "viewers":[{"email":OWNER,"sessionId":"other-owner","displayName":"Private owner","connected":true}],
            "phone":{"id":"fixture","attachName":"Synthetic phone","desiredState":"idle"},
            "stateBackend":"spacetime","serverTime":"2026-01-01T00:00:00Z","coldRestart":{}
        }))),
        calls: Arc::new(Mutex::new(Vec::new())),
    };
    let side_listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let side_origin = format!("http://{}", side_listener.local_addr().unwrap());
    let side_task = tokio::spawn(
        axum::serve(
            side_listener,
            Router::new()
                .fallback(any(sidecar))
                .with_state(fixture.clone()),
        )
        .into_future(),
    );
    let reserved = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = reserved.local_addr().unwrap().port();
    drop(reserved);
    let origin = format!("http://127.0.0.1:{port}");
    let mut process = Process(
        Command::new(binary)
            .env_clear()
            .env("PATH", std::env::var("PATH").unwrap_or_default())
            .env("TICKET_REMOTE_BIND_ADDR", "127.0.0.1")
            .env("TICKET_REMOTE_PORT", port.to_string())
            .env("TICKET_REMOTE_PUBLIC_BASE_URL", &origin)
            .env("TICKET_REMOTE_TICKET_ID", "contract")
            .env("TICKET_REMOTE_TICKET_DISPLAY_NAME", "Contract fixture")
            .env("TICKET_REMOTE_BOOTSTRAP_ADMIN_EMAIL", OWNER)
            .env("TICKET_REMOTE_AUTH_MODE", "spacetime")
            .env("TICKET_REMOTE_SESSION_SIGNING_KEY", KEY)
            .env("TICKET_REMOTE_SPACETIME_AUTH_CLIENT_ID", "synthetic-client")
            .env(
                "TICKET_REMOTE_SPACETIME_AUTH_ISSUER",
                format!("{side_origin}/oidc"),
            )
            .env("TICKET_REMOTE_STATE_BACKEND", "spacetime")
            .env("TICKET_REMOTE_SPACETIME_DATABASE", "disposable-contract")
            .env("TICKET_REMOTE_SPACETIME_CLIENT_URL", &side_origin)
            .env(
                "TICKET_REMOTE_SPACETIME_SIDECAR_WRITE_TOKEN_FILE",
                &token_file,
            )
            .env("TICKET_REMOTE_PHONE_BASE_URL", &side_origin)
            .env("TICKET_REMOTE_PHONE_BACKEND_ID", "fixture")
            .env(
                "TICKET_REMOTE_ACTIVE_PHONE_BACKEND_FILE",
                temp.path().join("active-phone.json"),
            )
            .stdout(Stdio::null())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap(),
    );
    let http = reqwest::Client::builder()
        .redirect(reqwest::redirect::Policy::none())
        .timeout(Duration::from_secs(4))
        .build()
        .unwrap();
    for _ in 0..100 {
        if let Some(exit) = process.0.try_wait().unwrap() {
            panic!("service exited: {exit}");
        }
        if http
            .get(format!("{origin}/api/v1/livez"))
            .send()
            .await
            .is_ok()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(30)).await;
    }
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let cookie = |email: &str| {
        format!(
            "ticket_remote_auth={}; ticket_remote_session=contract-session",
            signed_session(email, 1, now + 3600)
        )
    };
    let get = |path: &str, email: &str| {
        http.get(format!("{origin}{path}"))
            .header("Cookie", cookie(email))
    };
    let live = http
        .get(format!("{origin}/api/v1/livez"))
        .send()
        .await
        .unwrap();
    assert_eq!(live.status(), 200);
    assert_eq!(
        live.headers()["cache-control"],
        "no-store, no-cache, must-revalidate, max-age=0"
    );
    assert!(live.headers().contains_key("x-release-source-sha256"));
    let welcome = http.get(format!("{origin}/")).send().await.unwrap();
    assert_eq!(welcome.status(), 200);
    let welcome = welcome.text().await.unwrap();
    // Equivalent HTML entity spelling must not turn this into a template-byte test.
    assert!(
        welcome
            .replace("&#x2f;", "/")
            .contains("href=\"/api/v1/auth/start?returnTo=")
    );
    let anonymous = http
        .get(format!("{origin}/api/v1/auth/session"))
        .send()
        .await
        .unwrap();
    assert_eq!(anonymous.status(), 401);
    let session: Value = get("/api/v1/auth/session", MEMBER)
        .send()
        .await
        .unwrap()
        .error_for_status()
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(session["email"], MEMBER);
    assert_eq!(session["authenticated"], true);
    assert_eq!(session["sessionId"], "contract-session");
    assert!(session["state"].get("viewerCount").is_none());
    assert!(session["state"].get("viewerPresence").is_none());
    assert_eq!(
        session["spacetime"]["token"],
        "synthetic-member-database-token"
    );
    let admin: Value = get("/api/v1/auth/session", OWNER)
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    assert_eq!(admin["state"]["viewerCount"], 1);
    assert_eq!(admin["state"]["viewerPresence"][0]["label"], OWNER);
    for path in ["/api/v1/admin/state", "/api/v1/health", "/admin"] {
        assert_eq!(
            get(path, MEMBER).send().await.unwrap().status(),
            403,
            "{path}"
        );
    }
    assert_eq!(
        get("/owner/hdr-diagnostic", MEMBER)
            .send()
            .await
            .unwrap()
            .status(),
        404
    );
    assert_eq!(get("/admin", OWNER).send().await.unwrap().status(), 200);
    assert_eq!(
        get("/static/app.js", MEMBER).send().await.unwrap().status(),
        200
    );
    assert_eq!(
        http.get(format!("{origin}/static/app.js"))
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    let denied = http
        .post(format!("{origin}/api/v1/stream/prewarm"))
        .header("Cookie", cookie(MEMBER))
        .header("Origin", "https://attacker.example")
        .send()
        .await
        .unwrap();
    assert_eq!(denied.status(), 403);
    for path in [
        "/api/v1/control-code/request",
        "/api/v1/control/claim",
        "/api/v1/admin/ticket/reselect-latest",
    ] {
        assert_eq!(
            http.post(format!("{origin}{path}"))
                .send()
                .await
                .unwrap()
                .status(),
            410,
            "{path}"
        );
    }
    for token in [
        signed_session(MEMBER, 1, now - 1),
        signed_session(MEMBER, 2, now + 3600),
        format!("{}tamper", signed_session(MEMBER, 1, now + 3600)),
    ] {
        assert_eq!(
            http.get(format!("{origin}/api/v1/auth/session"))
                .header("Cookie", format!("ticket_remote_auth={token}"))
                .send()
                .await
                .unwrap()
                .status(),
            401
        );
    }
    fixture.snapshot.lock().unwrap()["members"][1]["active"] = json!(false);
    assert_eq!(
        get("/api/v1/stream/prewarm", MEMBER)
            .send()
            .await
            .unwrap()
            .status(),
        403
    );
    assert_eq!(
        get("/api/v1/auth/session", MEMBER)
            .send()
            .await
            .unwrap()
            .status(),
        401
    );
    assert!(
        fixture
            .calls
            .lock()
            .unwrap()
            .iter()
            .any(|(p, v)| p.ends_with("service-bootstrap") && v["ticketId"] == "contract")
    );
    side_task.abort();
}
