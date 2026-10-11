use std::{
    env,
    os::unix::process::CommandExt,
    process::{Command, Stdio},
    thread,
    time::Duration,
};

const USAGE: &str = include_str!("../usage.txt");

fn usage_error(message: &str) -> ! {
    eprint!("operational deployment reporter: {message}\n{USAGE}");
    std::process::exit(2)
}

fn safe(label: &str, value: &str, max: usize) {
    if value.is_empty()
        || value.len() > max
        || !value.as_bytes()[0].is_ascii_alphanumeric()
        || !value
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._:/@=-".contains(&b))
    {
        usage_error(&format!("{label} must be a 1-{max} character safe token"));
    }
}

fn millis(label: &str, value: &str) {
    if value.is_empty() || !value.bytes().all(|b| b.is_ascii_digit()) {
        usage_error(&format!("{label} must be a non-negative integer"));
    }
    if value.len() > 9 || value.parse::<u64>().unwrap_or(u64::MAX) > 604_800_000 {
        usage_error(&format!("{label} must not exceed seven days"));
    }
}

fn phase_bundle(value: &str) {
    if value == "-" {
        return;
    }
    if value.is_empty() || value.len() > 8256 {
        usage_error("phase bundle must be a compact safe value");
    }
    if value.starts_with('@') || value.ends_with('@') || value.contains("@@") {
        usage_error("phase bundle has an empty entry");
    }
    // The original read command consumes one line. The unmodified bundle is
    // still passed to the CLI and validated by the database.
    let first_line = value.split('\n').next().unwrap_or_default();
    if first_line.split('@').count() > 64 {
        usage_error("phase bundle must not exceed 64 entries");
    }
    for entry in first_line.split('@') {
        // Bash read accepts one or two trailing delimiters. Preserve that wire
        // contract; the database still validates the complete bundle.
        let mut fields = entry.splitn(5, '=');
        let name = fields.next().unwrap_or_default();
        let status = fields.next().unwrap_or_default();
        let duration = fields.next().unwrap_or_default();
        let total = fields.next().unwrap_or_default();
        if [name, status, duration, total].contains(&"")
            || fields.next().is_some_and(|v| !v.is_empty() && v != "=")
        {
            usage_error("phase bundle entries must be phase=status=duration=total");
        }
        safe("phase bundle phase", name, 100);
        if !["ok", "failed", "skipped"].contains(&status) {
            usage_error("phase bundle status must be ok, failed, or skipped");
        }
        millis("phase bundle duration", duration);
        millis("phase bundle total duration", total);
    }
}

fn setting(key: &str, default: &str) -> String {
    env::var(key)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}

fn bounded_setting(key: &str, default: &str, min: u64, max: u64) -> u64 {
    let raw = setting(key, default);
    // Existing shell arithmetic interprets a leading zero as octal.
    let radix = if raw.starts_with('0') { 8 } else { 10 };
    let value = u64::from_str_radix(&raw, radix).ok();
    if raw.is_empty()
        || !raw.bytes().all(|b| b.is_ascii_digit())
        || !value.is_some_and(|v| (min..=max).contains(&v))
    {
        usage_error(&format!("{key} must be between {min} and {max}"));
    }
    value.unwrap()
}

fn warn_or_fail(strict: bool, message: &str) -> ! {
    let mode = if strict { "" } else { " (best effort)" };
    eprintln!("operational deployment reporter{mode}: {message}");
    std::process::exit(i32::from(strict))
}

fn available(program: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let executable = |p: &std::path::Path| {
        p.metadata()
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    };
    if program.contains('/') {
        return executable(std::path::Path::new(program));
    }
    env::split_paths(&env::var_os("PATH").unwrap_or_default()).any(|p| executable(&p.join(program)))
}

const MAINCLOUD: &str = "https://maincloud.spacetimedb.com";
const LOAD_PUBLISHER: &str = r#"
set +x
set -euo pipefail
for name in ${!OPS_@}; do
  case "$name" in
    OPS_SPACETIME_PUBLISH_TOKEN|OPS_SPACETIME_PUBLISH_TOKEN_FILE) ;;
    *) unset "$name" ;;
  esac
done
source "$1"
ops_load_credential OPS_SPACETIME_PUBLISH_TOKEN
if [[ -n "${OPS_SPACETIME_PUBLISH_TOKEN+x}" ]]; then
  export -n OPS_SPACETIME_PUBLISH_TOKEN
fi
unset OPS_SPACETIME_PUBLISH_TOKEN_FILE
if [[ -n "${OPS_SPACETIME_PUBLISH_TOKEN+x}" ]]; then
  printf '%s' "$OPS_SPACETIME_PUBLISH_TOKEN" | python3 -c 'import json,sys; value=sys.stdin.read(); sys.stdout.write("spacetimedb_token = "+json.dumps(value,ensure_ascii=False).replace(chr(127),"\u007f")+"\n")'
fi
"#;

fn load_publisher_config() -> Result<Option<Vec<u8>>, ()> {
    let env_sh = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../tools/cloud/env.sh");
    let output = Command::new("bash")
        .args(["-c", LOAD_PUBLISHER, "publisher-load", env_sh])
        .env_remove("ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .map_err(|_| ())?;
    let _private_loader_stderr = output.stderr;
    if !output.status.success() {
        return Err(());
    }
    if output.stdout.is_empty() {
        Ok(None)
    } else {
        Ok(Some(output.stdout))
    }
}

fn write_config(child: &mut std::process::Child, config: &[u8]) -> bool {
    use std::os::unix::io::AsRawFd;
    let Some(stdin) = child.stdin.take() else {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    };
    let fd = stdin.as_raw_fd();
    let flags = unsafe { libc::fcntl(fd, libc::F_GETFL) };
    if flags < 0 || unsafe { libc::fcntl(fd, libc::F_SETFL, flags | libc::O_NONBLOCK) } == -1 {
        drop(stdin);
        let _ = child.kill();
        let _ = child.wait();
        return false;
    }
    let wrote = unsafe { libc::write(fd, config.as_ptr().cast(), config.len()) };
    drop(stdin);
    if wrote < 0 || wrote as usize != config.len() {
        let _ = child.kill();
        let _ = child.wait();
        return false;
    }
    true
}

fn main() {
    let mut args = env::args().skip(1);
    let command = args
        .next()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| usage_error("a command is required"));
    if command == "detach-report" {
        let arguments: Vec<_> = args.collect();
        if !arguments
            .first()
            .is_some_and(|command| command == "run-start" || command == "run-complete")
        {
            usage_error("detach-report requires run-start or run-complete");
        }
        let result = env::current_exe().and_then(|executable| {
            let mut worker = Command::new(executable);
            worker
                .args(arguments)
                .arg("--wait")
                .stdin(Stdio::null())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
            unsafe {
                worker.pre_exec(|| {
                    if libc::setsid() == -1 {
                        Err(std::io::Error::last_os_error())
                    } else {
                        Ok(())
                    }
                });
            }
            worker.spawn()
        });
        if result.is_err() {
            warn_or_fail(false, "detached worker unavailable");
        }
        return;
    }
    if command == "clock-millis" {
        if args.next().is_some() {
            eprintln!("operational deployment reporter: clock-millis accepts no arguments");
            std::process::exit(2);
        }
        let mut now = libc::timespec {
            tv_sec: 0,
            tv_nsec: 0,
        };
        if unsafe { libc::clock_gettime(libc::CLOCK_MONOTONIC, &mut now) } != 0
            || now.tv_sec < 0
            || !(0..1_000_000_000).contains(&now.tv_nsec)
        {
            eprintln!("operational deployment reporter: monotonic clock unavailable");
            std::process::exit(1);
        }
        println!(
            "{}",
            i128::from(now.tv_sec) * 1000 + i128::from(now.tv_nsec) / 1_000_000
        );
        return;
    }
    let (mut run, mut source, mut action, mut status) =
        (String::new(), String::new(), String::new(), String::new());
    let (mut release, mut profile, mut target) =
        ("none".to_string(), "none".to_string(), "none".to_string());
    let (mut total, mut bundle, mut event) = ("0".to_string(), None, String::new());
    let mut database = setting("OPERATIONAL_LOGGING_DATABASE", "operational-logging-prod");
    let mut server = setting(
        "OPERATIONAL_LOGGING_HOST",
        "https://maincloud.spacetimedb.com",
    );
    let program_override = env::var("OPERATIONAL_LOGGING_SPACETIME_BIN")
        .ok()
        .is_some_and(|value| !value.is_empty());
    let root_override = env::var("OPERATIONAL_LOGGING_SPACETIME_ROOT")
        .ok()
        .is_some_and(|value| !value.is_empty());
    let mut program = setting("OPERATIONAL_LOGGING_SPACETIME_BIN", "spacetime");
    let mut auth_root = setting("OPERATIONAL_LOGGING_SPACETIME_ROOT", "");
    let (mut asynchronous, mut strict) = (true, false);
    let (mut explicit_program, mut explicit_root) = (false, false);
    while let Some(flag) = args.next() {
        if flag == "--wait" {
            asynchronous = false;
            continue;
        }
        if flag == "--strict" {
            strict = true;
            asynchronous = false;
            continue;
        }
        explicit_program |= flag == "--spacetime";
        explicit_root |= flag == "--spacetime-root";
        if flag == "-h" || flag == "--help" {
            print!("{USAGE}");
            return;
        }
        let slot = match flag.as_str() {
            "--run-id" => &mut run,
            "--source" => &mut source,
            "--action" => &mut action,
            "--status" => &mut status,
            "--release-id" => &mut release,
            "--profile" => &mut profile,
            "--target" => &mut target,
            "--total-duration-ms" => &mut total,
            "--event-id" => &mut event,
            "--database" => &mut database,
            "--server" => &mut server,
            "--spacetime" => &mut program,
            "--spacetime-root" => &mut auth_root,
            "--phase-bundle" => bundle.get_or_insert_with(String::new),
            _ => usage_error(&format!("unknown option: {flag}")),
        };
        *slot = args
            .next()
            .unwrap_or_else(|| usage_error(&format!("{flag} requires a value")));
    }
    let retries = bounded_setting("OPERATIONAL_LOGGING_RETRY_ATTEMPTS", "7", 1, 10);
    let mut delay = bounded_setting("OPERATIONAL_LOGGING_RETRY_BASE_DELAY_SECONDS", "1", 0, 30);
    for (label, value, max) in [("run id", &run, 120), ("source", &source, 16)] {
        safe(label, value, max);
    }
    if source != "ops" && source != "pixel" {
        usage_error("source must be ops or pixel");
    }
    for (label, value, max) in [
        ("action", &action, 80),
        ("release id", &release, 160),
        ("profile", &profile, 48),
        ("target", &target, 160),
        ("database", &database, 120),
    ] {
        safe(label, value, max);
    }
    millis("total duration", &total);
    let quote = |v: &str| format!("\"{v}\"");
    let (reducer, values) = match command.as_str() {
        "run-start" => {
            if status.is_empty() {
                status = "running".into();
            }
            if status != "running" {
                usage_error("run-start status must be running");
            }
            if event.is_empty() {
                event = format!("{run}:run:started:{total}");
            }
            (
                "operationallog_append_deployment_run",
                vec![
                    quote(&event),
                    quote(&run),
                    quote(&source),
                    quote(&action),
                    quote("started"),
                    quote("running"),
                    quote(&release),
                    quote(&profile),
                    quote(&target),
                    total.clone(),
                ],
            )
        }
        "run-complete" => {
            let bundle = bundle
                .as_deref()
                .unwrap_or_else(|| usage_error("run-complete requires --phase-bundle"));
            if !["ok", "failed", "cancelled"].contains(&status.as_str()) {
                usage_error("run-complete status must be ok, failed, or cancelled");
            }
            phase_bundle(bundle);
            if event.is_empty() {
                event = format!("{run}:run:finished:{total}");
            }
            (
                "operationallog_append_deployment_completed_run",
                vec![
                    quote(&event),
                    quote(&run),
                    quote(&source),
                    quote(&action),
                    quote(&status),
                    quote(&release),
                    quote(&profile),
                    quote(&target),
                    total.clone(),
                    quote(bundle),
                ],
            )
        }
        _ => usage_error("command must be run-start or run-complete"),
    };
    safe("event id", &event, 180);
    if !available(&program) {
        warn_or_fail(strict, &format!("spacetime CLI is unavailable: {program}"));
    }
    let auto = !explicit_program
        && !explicit_root
        && !program_override
        && !root_override
        && server == MAINCLOUD;
    let config = if auto {
        match load_publisher_config() {
            Ok(config) => config,
            Err(()) => warn_or_fail(strict, "publisher credential unavailable"),
        }
    } else {
        None
    };
    let attempts = if strict { 1 } else { retries };
    let spawn_call = |config: Option<&[u8]>| {
        let mut call = Command::new(&program);
        call.env_remove("OPS_SPACETIME_PUBLISH_TOKEN")
            .env_remove("OPS_SPACETIME_PUBLISH_TOKEN_FILE");
        if auto {
            for (key, _) in env::vars_os() {
                let bytes = key.as_encoded_bytes();
                if bytes.starts_with(b"OPS_")
                    || bytes == b"ARBUZAS_TICKET_REMOTE_SERVICE_EVENT_TOKEN"
                {
                    call.env_remove(key);
                }
            }
        }
        if !auth_root.is_empty() {
            call.args(["--root-dir", &auth_root]);
        }
        if config.is_some() {
            call.args(["--config-path", "/dev/stdin"])
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::null());
        }
        call.args([
            "call", "--no-config", "-y", "--server", &server, &database, reducer,
        ])
        .args(&values);
        call
    };
    if asynchronous {
        let mut call = spawn_call(config.as_deref());
        call.stdout(Stdio::null()).stderr(Stdio::null());
        if config.is_none() {
            call.stdin(Stdio::null());
        }
        // Match nohup: the single CLI invocation outlives its reporting caller.
        // No retry owner or second writer is created for a detached call.
        unsafe {
            call.pre_exec(|| {
                libc::signal(libc::SIGHUP, libc::SIG_IGN);
                Ok(())
            });
        }
        match call.spawn() {
            Ok(mut child) => {
                if let Some(config) = &config {
                    if !write_config(&mut child, config) {
                        warn_or_fail(false, "SpacetimeDB call failed");
                    }
                }
            }
            Err(_) if config.is_some() => warn_or_fail(false, "SpacetimeDB call failed"),
            Err(_) => {}
        }
        return;
    }
    for attempt in 0..attempts {
        match spawn_call(config.as_deref()).spawn() {
            Ok(mut child) => {
                let wrote = config.as_deref().is_none_or(|config| write_config(&mut child, config));
                if wrote {
                    match child.wait() {
                        Ok(status) if status.success() => return,
                        Err(error) => eprintln!(
                            "operational deployment reporter: cannot execute CLI: {}",
                            error.kind()
                        ),
                        _ => {}
                    }
                }
            }
            Err(error) => eprintln!(
                "operational deployment reporter: cannot execute CLI: {}",
                error.kind()
            ),
        }
        if attempt + 1 == attempts {
            break;
        }
        if delay > 0 {
            thread::sleep(Duration::from_secs(delay));
        }
        delay = (delay * 2).min(30);
    }
    warn_or_fail(strict, "SpacetimeDB call failed")
}
