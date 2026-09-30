//! Read-only SQL reports. The installed Spacetime CLI retains authentication.
use chrono::{Duration, SecondsFormat, Utc};
use std::{collections::BTreeMap, env, io::Write, process::Stdio};
use tokio::{
    io::AsyncReadExt,
    process::Command,
    signal::unix::{SignalKind, signal},
};
unsafe extern "C" {
    fn kill(pid: i32, signal: i32) -> i32;
}

fn setting(names: &[&str], fallback: &str) -> String {
    names
        .iter()
        .filter_map(|name| env::var(name).ok())
        .find(|value| !value.is_empty())
        .unwrap_or_else(|| fallback.into())
}
fn quote(value: &str) -> String {
    value.replace('\'', "''")
}
fn since(name: &str, age: Duration) -> String {
    setting(
        &[name],
        &(Utc::now() - age).to_rfc3339_opts(SecondsFormat::Secs, true),
    )
}
fn clean(value: &str) -> &str {
    let value = value.trim();
    let value = value.strip_prefix('"').unwrap_or(value);
    value.strip_suffix('"').unwrap_or(value)
}
async fn sql(server: &str, database: &str, query: &str) -> (i32, Vec<u8>, bool) {
    let mut term = match signal(SignalKind::terminate()) {
        Ok(signal) => signal,
        Err(error) => {
            eprintln!("ticket report: {error}");
            return (1, Vec::new(), false);
        }
    };
    let mut command = Command::new("spacetime");
    command
        .args(["sql", "-s", server, database, query])
        .stdout(Stdio::piped())
        .stderr(Stdio::inherit())
        .kill_on_drop(true);
    // The CLI version launcher may spawn its selected CLI. Give this owned
    // query a private group so interruption removes both before returning.
    use std::os::unix::process::CommandExt;
    command.as_std_mut().process_group(0);
    let mut child = match command.spawn() {
        Ok(child) => child,
        Err(error) => {
            eprintln!("ticket report: spacetime: {error}");
            let code = match error.kind() {
                std::io::ErrorKind::NotFound => 127,
                std::io::ErrorKind::PermissionDenied => 126,
                _ => 1,
            };
            return (code, Vec::new(), false);
        }
    };
    let mut stdout = child.stdout.take().expect("piped SQL stdout");
    let reader = tokio::spawn(async move {
        let mut bytes = Vec::new();
        stdout.read_to_end(&mut bytes).await.map(|_| bytes)
    });
    let (code, interrupted) = tokio::select! {
        status = child.wait() => match status {
            Ok(status) => {
                use std::os::unix::process::ExitStatusExt;
                (status.code().unwrap_or_else(|| 128 + status.signal().unwrap_or(1)), false)
            }
            Err(error) => { eprintln!("ticket report: {error}"); (1, false) }
        },
        _ = term.recv() => {
            if let Some(pid) = child.id() { unsafe { kill(-(pid as i32), 9); } }
            let _ = child.kill().await; let _ = child.wait().await; (143, true)
        },
        _ = tokio::signal::ctrl_c() => {
            if let Some(pid) = child.id() { unsafe { kill(-(pid as i32), 9); } }
            let _ = child.kill().await; let _ = child.wait().await; (130, true)
        },
    };
    let bytes = match reader.await {
        Ok(Ok(bytes)) => bytes,
        _ => {
            eprintln!("ticket report: could not read SQL output");
            return (1, Vec::new(), false);
        }
    };
    (code, bytes, interrupted)
}
fn print_bytes(bytes: &[u8]) -> bool {
    std::io::stdout().write_all(bytes).is_ok()
}
pub async fn run(action: &str, args: &[String]) -> i32 {
    if action == "activation-report"
        && args
            .first()
            .is_some_and(|s| matches!(s.as_str(), "--help" | "-h"))
    {
        let program = setting(&["TICKET_REPORT_PROGRAM"], "report-activation-ledger.sh");
        println!(
            "Usage: {program}\nReports trailing 30-day activation aggregates for one logical Ticket lane.\nSet TICKET_REMOTE_SPACETIME_HOST, TICKET_REMOTE_SPACETIME_DATABASE, TICKET_REMOTE_TICKET_ID, or ACTIVATION_REPORT_SINCE to override defaults."
        );
        return 0;
    }
    let server = setting(
        &["TICKET_REMOTE_SPACETIME_HOST", "SPACETIME_HOST"],
        "https://maincloud.spacetimedb.com",
    );
    let database = setting(
        &["TICKET_REMOTE_SPACETIME_DATABASE", "SPACETIME_DATABASE"],
        "ticket-remote-prod-v3",
    );
    let ticket = setting(&["TICKET_REMOTE_TICKET_ID"], "vivi-default");
    let ticket_sql = quote(&ticket);
    if action == "activation-report" {
        let since = quote(&since("ACTIVATION_REPORT_SINCE", Duration::days(30)));
        let query = format!(
            "SELECT occurrenceDay, flow, admission, outcome, reason, occurrenceCount FROM ticketremote_activation_history WHERE ticketId = '{ticket_sql}' AND backendId = 'pixel' AND occurredAt >= '{since}';"
        );
        let (code, bytes, _) = sql(&server, &database, &query).await;
        if code != 0 {
            return code;
        }
        let mut totals: BTreeMap<Vec<String>, f64> = BTreeMap::new();
        for line in String::from_utf8_lossy(&bytes).split('\n').skip(2) {
            let fields: Vec<_> = line.split('|').map(clean).collect();
            if line.starts_with("---")
                || fields.len() < 6
                || fields[..5].iter().any(|s| s.is_empty())
            {
                continue;
            }
            *totals
                .entry(fields[..5].iter().map(|s| s.to_string()).collect())
                .or_default() += fields[5].parse::<f64>().unwrap_or(0.);
        }
        println!("occurrenceDay | flow | admission | outcome | reason | count");
        for (fields, total) in totals {
            println!("{} | {total}", fields.join(" | "));
        }
        return 0;
    }
    let logging_server = setting(
        &[
            "TICKET_REMOTE_OPERATIONAL_LOGGING_HOST",
            "OPERATIONAL_LOGGING_HOST",
        ],
        "https://maincloud.spacetimedb.com",
    );
    let logging_database = setting(
        &[
            "TICKET_REMOTE_OPERATIONAL_LOGGING_DATABASE",
            "OPERATIONAL_LOGGING_DATABASE",
        ],
        "operational-logging-prod",
    );
    let since = since("TRACE_SINCE", Duration::minutes(30));
    let since_sql = quote(&since);
    let limit: String = setting(&["TRACE_LIMIT"], "80")
        .chars()
        .filter(char::is_ascii_digit)
        .collect();
    let limit = if limit.is_empty() { "80" } else { &limit };
    println!(
        "server={server}\ndatabase={database}\nlogging_server={logging_server}\nlogging_database={logging_database}\nticket={ticket}\nsince={since}"
    );
    let queries = [
        (
            "desired state",
            format!(
                "SELECT ticketId, backendId, desiredActive, viewerCount, reason, revision, updatedBy, updatedAt FROM ticketremote_stream_desired_state WHERE ticketId = '{ticket_sql}';"
            ),
        ),
        (
            "relay report",
            format!(
                "SELECT ticketId, backendId, videoClients, streamVerdict, lastFrameAgoMillis, framesForwarded, updatedAt FROM ticketremote_relay_current_report WHERE ticketId = '{ticket_sql}';"
            ),
        ),
        (
            "phone report",
            format!(
                "SELECT ticketId, backendId, streamState, desiredActive, lastCommandId, lastCommandRevision, updatedAt FROM ticketremote_phone_current_report WHERE ticketId = '{ticket_sql}';"
            ),
        ),
        (
            "pending commands",
            format!(
                "SELECT id, backendId, commandType, status, reason, revision, createdAt, updatedAt, expiresAt FROM ticketremote_stream_command WHERE ticketId = '{ticket_sql}' LIMIT {limit};"
            ),
        ),
    ];
    for (title, query) in queries {
        println!("\n## {title}");
        let _ = std::io::stdout().flush();
        let (code, bytes, _) = sql(&server, &database, &query).await;
        if !print_bytes(&bytes) {
            return 1;
        }
        if code != 0 {
            return code;
        }
    }
    println!("\n## recent trace rows");
    let _ = std::io::stdout().flush();
    let query = format!(
        "SELECT occurredAt, recordedAt, source, level, event, correlationId, detailJson FROM operationallog_event WHERE domain = 'ticket' AND scopeId = '{ticket_sql}' AND occurredAt >= '{since_sql}';"
    );
    let (code, bytes, interrupted) = sql(&logging_server, &logging_database, &query).await;
    if code != 0 {
        return if interrupted { code } else { 1 };
    }
    let text = String::from_utf8_lossy(&bytes);
    let mut lines = text.trim_end_matches('\n').split('\n');
    for header in lines.by_ref().take(2) {
        println!("{header}");
    }
    let mut rows: Vec<_> = lines.collect();
    rows.sort_unstable_by(|a, b| b.cmp(a));
    let limit = limit.parse::<usize>().unwrap_or(usize::MAX);
    for row in rows.into_iter().take(limit) {
        println!("{row}");
    }
    0
}
