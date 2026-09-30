//! Own the existing ADB forward, socat proxy, health policy and bounded reporters.
use serde_json::json;
use std::{
    env,
    io::{self, Read, Write},
    os::unix::process::CommandExt,
    process::{self, Child, Command, ExitStatus, Stdio},
    sync::atomic::{AtomicBool, AtomicI32, Ordering},
    thread,
    time::{Duration, Instant},
};

static STOP: AtomicBool = AtomicBool::new(false);
static STOP_SIGNAL: AtomicI32 = AtomicI32::new(0);
extern "C" fn stop(signal: libc::c_int) {
    STOP_SIGNAL.store(signal, Ordering::Relaxed);
    STOP.store(true, Ordering::Relaxed);
}
fn stopping() -> bool {
    STOP.load(Ordering::Relaxed)
}
fn setting(name: &str, default: &str) -> String {
    env::var(name)
        .ok()
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| default.into())
}
fn phone(name: &str, default: &str) -> String {
    setting(&format!("TICKET_PHONE_{name}"), default)
}
fn delay(value: &str) -> io::Result<Duration> {
    value
        .parse::<f64>()
        .ok()
        .filter(|v| v.is_finite() && *v >= 0.0)
        .and_then(|v| Duration::try_from_secs_f64(v).ok())
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "invalid phone bridge interval"))
}
fn pause(duration: Duration) {
    let until = Instant::now() + duration;
    while !stopping() && Instant::now() < until {
        thread::sleep(
            until
                .saturating_duration_since(Instant::now())
                .min(Duration::from_millis(20)),
        );
    }
}

fn spawn(mut command: Command) -> io::Result<Child> {
    let parent = process::id() as libc::pid_t;
    unsafe {
        command.pre_exec(move || {
            if libc::setpgid(0, 0) != 0 {
                return Err(io::Error::last_os_error());
            }
            #[cfg(target_os = "linux")]
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM) != 0 {
                return Err(io::Error::last_os_error());
            }
            if libc::getppid() != parent {
                libc::_exit(1);
            }
            Ok(())
        });
    }
    command.spawn()
}

fn terminate(child: &mut Child) {
    // Children own their process group, including socat's connection workers.
    unsafe {
        libc::kill(-(child.id() as libc::pid_t), libc::SIGTERM);
    }
    // Keep the leader unreaped until its group is gone, so its PID cannot be
    // reused while cleanup signals still target the owned group.
    thread::sleep(Duration::from_millis(200));
    unsafe {
        libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
    }
    let _ = child.wait();
}

fn ended(child: &Child) -> io::Result<bool> {
    let mut information = unsafe { std::mem::zeroed::<libc::siginfo_t>() };
    if unsafe {
        libc::waitid(
            libc::P_PID,
            child.id(),
            &mut information,
            libc::WEXITED | libc::WNOHANG | libc::WNOWAIT,
        )
    } != 0
    {
        let error = io::Error::last_os_error();
        return if error.kind() == io::ErrorKind::Interrupted {
            Ok(false)
        } else {
            Err(error)
        };
    }
    #[cfg(target_os = "linux")]
    let pid = unsafe { information.si_pid() };
    #[cfg(not(target_os = "linux"))]
    let pid = information.si_pid;
    Ok(pid != 0)
}

fn finish(child: &mut Child) -> io::Result<ExitStatus> {
    unsafe {
        libc::kill(-(child.id() as libc::pid_t), libc::SIGKILL);
    }
    child.wait()
}

fn invoke(mut command: Command, capture: bool, cleanup: bool) -> io::Result<(ExitStatus, Vec<u8>)> {
    command.stdin(Stdio::null()).stderr(Stdio::null());
    command.stdout(if capture {
        Stdio::piped()
    } else {
        Stdio::null()
    });
    let mut child = spawn(command)?;
    let reader = child.stdout.take().map(|mut pipe| {
        thread::spawn(move || {
            let mut bytes = Vec::new();
            pipe.read_to_end(&mut bytes).map(|_| bytes)
        })
    });
    let until = cleanup.then(|| Instant::now() + Duration::from_secs(1));
    let result = loop {
        match ended(&child) {
            Ok(true) => break finish(&mut child),
            Ok(false) => {}
            Err(error) => {
                terminate(&mut child);
                break Err(error);
            }
        }
        if (!cleanup && stopping()) || until.is_some_and(|t| Instant::now() >= t) {
            terminate(&mut child);
            break Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "phone bridge stopped",
            ));
        }
        thread::sleep(Duration::from_millis(10));
    };
    let bytes = reader
        .map(|r| {
            r.join()
                .unwrap_or_else(|_| Err(io::Error::other("adapter reader failed")))
        })
        .transpose()?
        .unwrap_or_default();
    result.map(|status| (status, bytes))
}

struct Health {
    target: String,
    device: String,
    forward: String,
    timeout: String,
}
impl Health {
    fn new() -> Self {
        Self {
            target: phone("ADB_TARGET", "100.76.50.43:5555"),
            device: phone("DEVICE_PORT", "9388"),
            forward: phone("ADB_FORWARD_PORT", "19389"),
            timeout: phone("HEALTH_TIMEOUT", "2"),
        }
    }
    fn adb(
        &self,
        args: &[&str],
        capture: bool,
        cleanup: bool,
    ) -> io::Result<(ExitStatus, Vec<u8>)> {
        let mut command = Command::new("adb");
        command.args(["-s", &self.target]).args(args);
        invoke(command, capture, cleanup)
    }
    fn ready(&self, mode: &str, diagnostics: bool) -> Result<(), String> {
        let mut command = Command::new("curl");
        command.args([
            "--disable",
            "-sS",
            "--max-time",
            &self.timeout,
            "--write-out",
            "\n__TICKET_HTTP_STATUS__:%{http_code}",
            &format!("http://127.0.0.1:{}/api/v1/health", self.forward),
        ]);
        let endpoint = match invoke(command, true, false) {
            Ok((status, bytes)) if status.success() => {
                let output = String::from_utf8_lossy(&bytes);
                let output = output.trim_end_matches('\n');
                let (body, status) = output
                    .rsplit_once("__TICKET_HTTP_STATUS__:")
                    .unwrap_or(("", output));
                if status != "200" {
                    Err(format!(
                        "forwarded phone health endpoint returned HTTP {status}"
                    ))
                } else {
                    let compact: String = body
                        .chars()
                        .filter(|c| !matches!(c, ' ' | '\t' | '\n' | '\r' | '\u{b}' | '\u{c}'))
                        .collect();
                    if compact == "{\"ok\":true}" || compact.starts_with("{\"ok\":true,") {
                        Ok(())
                    } else {
                        Err("forwarded phone health endpoint did not report ok=true".into())
                    }
                }
            }
            _ => Err("forwarded phone health endpoint is unavailable".into()),
        };
        if endpoint.is_ok() && mode == "fast" {
            return Ok(());
        }
        if stopping() {
            return endpoint;
        }
        if mode == "strict" || diagnostics {
            if !self
                .adb(&["get-state"], false, false)
                .is_ok_and(|(status, _)| status.success())
            {
                return Err(format!("ADB target is not connected: {}", self.target));
            }
            let expected = format!("{} tcp:{} tcp:{}", self.target, self.forward, self.device);
            if !self
                .adb(&["forward", "--list"], true, false)
                .is_ok_and(|(status, bytes)| {
                    status.success()
                        && bytes
                            .split(|byte| *byte == b'\n')
                            .any(|line| line == expected.as_bytes())
                })
            {
                return Err(format!("missing ADB forward: {expected}"));
            }
        }
        endpoint
    }
    fn remove(&self) {
        let _ = self.adb(
            &["forward", "--remove", &format!("tcp:{}", self.forward)],
            false,
            true,
        );
    }
}

fn health(args: &[String]) -> i32 {
    let mut mode = phone("HEALTH_MODE", "fast");
    match args.first().map(String::as_str).unwrap_or("") {
        "--strict" => mode = "strict".into(),
        "--fast" => mode = "fast".into(),
        "" => {}
        _ => {
            eprintln!("usage: ticket-phone-bridge-health [--fast|--strict]");
            return 2;
        }
    }
    if !["fast", "strict"].contains(&mode.as_str()) {
        eprintln!("ticket phone bridge health failed: invalid health mode: {mode}");
        return 2;
    }
    match Health::new().ready(&mode, phone("HEALTH_DIAGNOSTICS", "1") == "1") {
        Ok(()) => 0,
        Err(reason) => {
            if !stopping() {
                eprintln!("ticket phone bridge health failed: {reason}");
            }
            1
        }
    }
}

fn quoted(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
            .replace('\r', "\\r")
    )
}
struct Reporter {
    url: String,
    token: String,
    connect: String,
    timeout: String,
    children: Vec<Child>,
}
impl Reporter {
    fn new() -> Self {
        Self {
            url: phone("BRIDGE_EVENT_SINK_URL", ""),
            token: phone("BRIDGE_EVENT_SINK_TOKEN", ""),
            connect: phone("BRIDGE_EVENT_CONNECT_TIMEOUT", "0.25"),
            timeout: phone("BRIDGE_EVENT_TIMEOUT", "1"),
            children: Vec::new(),
        }
    }
    fn reap(&mut self) {
        self.children.retain_mut(|child| {
            if ended(child).unwrap_or(false) {
                let _ = finish(child);
                false
            } else {
                true
            }
        });
    }
    fn emit(&mut self, cycle: u64, action: &str, status: &str, reason: &str, count: u64) {
        self.reap();
        if self.url.is_empty() || self.token.is_empty() || stopping() {
            return;
        }
        let body = json!({"source":"ticket_phone_bridge","category":"bridge","action":action,"status":status,"reason":reason,"backendId":"pixel","safeState":{"cycle":cycle},"count":count}).to_string();
        let config = format!(
            "silent\nshow-error\nfail\nheader = {}\nheader = {}\nconnect-timeout = {}\nmax-time = {}\ndata = {}\nurl = {}\n",
            quoted(&format!("Authorization: Bearer {}", self.token)),
            quoted("Content-Type: application/json"),
            quoted(&self.connect),
            quoted(&self.timeout),
            quoted(&body),
            quoted(&self.url)
        );
        let mut command = Command::new("curl");
        command
            .args(["--disable", "--config", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        if let Ok(mut child) = spawn(command) {
            if child
                .stdin
                .take()
                .is_some_and(|mut pipe| pipe.write_all(config.as_bytes()).is_err())
            {
                terminate(&mut child);
            } else {
                self.children.push(child);
            }
        }
    }
}
impl Drop for Reporter {
    fn drop(&mut self) {
        let until = Instant::now() + delay(&self.timeout).unwrap_or(Duration::from_secs(1));
        while !stopping() && !self.children.is_empty() && Instant::now() < until {
            self.reap();
            thread::sleep(Duration::from_millis(10));
        }
        for child in &mut self.children {
            terminate(child);
        }
    }
}

struct Bridge {
    health: Health,
    proxy: Option<Child>,
    reporter: Reporter,
    cycle: u64,
    retry: Duration,
    interval: Duration,
    stable_interval: Duration,
    stable_after: u64,
    failure_retry: Duration,
    failure_threshold: u64,
    max_cycles: u64,
    bridge_port: String,
    health_command: String,
}
impl Bridge {
    fn new() -> io::Result<Self> {
        let number = |name, default| {
            phone(name, default).parse::<u64>().map_err(|_| {
                io::Error::new(io::ErrorKind::InvalidInput, "invalid phone bridge count")
            })
        };
        Ok(Self {
            health: Health::new(),
            proxy: None,
            reporter: Reporter::new(),
            cycle: 0,
            retry: delay(&phone("RETRY_DELAY", "2"))?,
            interval: delay(&phone("HEALTH_INTERVAL", "5"))?,
            stable_interval: delay(&phone("HEALTH_STABLE_INTERVAL", "15"))?,
            stable_after: number("HEALTH_STABLE_AFTER", "3")?,
            failure_retry: delay(&phone("HEALTH_FAILURE_RETRY_DELAY", "0.5"))?,
            failure_threshold: number("HEALTH_FAILURE_THRESHOLD", "2")?,
            max_cycles: number("MAX_CYCLES", "0")?,
            bridge_port: phone("BRIDGE_PORT", "9388"),
            health_command: phone(
                "HEALTH_COMMAND",
                "/usr/local/bin/ticket-phone-bridge-health",
            ),
        })
    }
    fn emit(&mut self, action: &str, status: &str, reason: &str, count: u64) {
        self.reporter
            .emit(self.cycle, action, status, reason, count);
    }
    fn ready(&self) -> bool {
        if self.health_command == "/usr/local/bin/ticket-phone-bridge-health" {
            let mode = phone("HEALTH_MODE", "fast");
            ["fast", "strict"].contains(&mode.as_str()) && self.health.ready(&mode, false).is_ok()
        } else {
            let mut command = Command::new(&self.health_command);
            command.env("TICKET_PHONE_HEALTH_DIAGNOSTICS", "0");
            invoke(command, false, false).is_ok_and(|(status, _)| status.success())
        }
    }
    fn stop_proxy(&mut self) {
        if let Some(mut proxy) = self.proxy.take() {
            terminate(&mut proxy);
        }
    }
    fn recover(&mut self) -> bool {
        self.health.remove();
        if stopping() {
            return false;
        }
        if !self
            .health
            .adb(&["get-state"], false, false)
            .is_ok_and(|(status, _)| status.success())
        {
            let mut command = Command::new("adb");
            command.args(["connect", &self.health.target]);
            let _ = invoke(command, false, false);
        }
        if stopping() {
            return false;
        }
        if !self
            .health
            .adb(&["get-state"], false, false)
            .is_ok_and(|(status, _)| status.success())
        {
            self.emit(
                "adb_connect_failed",
                "failed",
                "adb_state_unavailable",
                self.cycle,
            );
            return false;
        }
        if !self
            .health
            .adb(
                &[
                    "forward",
                    &format!("tcp:{}", self.health.forward),
                    &format!("tcp:{}", self.health.device),
                ],
                false,
                false,
            )
            .is_ok_and(|(status, _)| status.success())
        {
            self.emit(
                "adb_forward_failed",
                "failed",
                "adb_forward_unavailable",
                self.cycle,
            );
            return false;
        }
        if !self.ready() {
            self.emit(
                "forwarded_phone_health_failed",
                "failed",
                "phone_health_unavailable",
                self.cycle,
            );
            return false;
        }
        self.emit("adb_forward_ready", "ok", "phone_health_ok", self.cycle);
        true
    }
    fn proxy_running(&mut self) -> bool {
        let Some(proxy) = self.proxy.as_mut() else {
            return false;
        };
        if ended(proxy).unwrap_or(true) {
            let _ = finish(proxy);
            self.proxy = None;
            false
        } else {
            true
        }
    }
    fn monitor(&mut self) -> bool {
        let mut interval = self.interval;
        let mut successes = 0;
        let mut failures = 0;
        while !stopping() && self.proxy_running() {
            pause(interval);
            if stopping() || !self.proxy_running() {
                break;
            }
            if self.ready() {
                if failures > 0 {
                    self.emit(
                        "forwarded_phone_health_recovered",
                        "ok",
                        "health_check_recovered",
                        failures,
                    );
                }
                failures = 0;
                successes += 1;
                interval = if successes >= self.stable_after {
                    self.stable_interval
                } else {
                    self.interval
                };
            } else {
                if stopping() {
                    break;
                }
                successes = 0;
                failures += 1;
                self.emit(
                    "forwarded_phone_health_failed",
                    "failed",
                    "health_check_failed",
                    failures,
                );
                if failures >= self.failure_threshold {
                    self.stop_proxy();
                    return false;
                }
                interval = self.failure_retry;
            }
        }
        true
    }
    fn run(&mut self) {
        while !stopping() {
            self.cycle += 1;
            self.emit("loop_cycle_started", "ok", "bridge_loop", self.cycle);
            let ready = if self.ready() {
                self.emit(
                    "adb_forward_ready",
                    "ok",
                    "existing_phone_health_ok",
                    self.cycle,
                );
                true
            } else {
                !stopping() && self.recover()
            };
            if stopping() {
                break;
            }
            if ready {
                let mut command = Command::new("socat");
                command
                    .args([
                        format!(
                            "TCP-LISTEN:{},fork,reuseaddr,bind=0.0.0.0",
                            self.bridge_port
                        ),
                        format!("TCP:127.0.0.1:{}", self.health.forward),
                    ])
                    .stdin(Stdio::null());
                self.proxy = spawn(command).ok();
                self.emit("proxy_opened", "ok", "socat_started", self.cycle);
                let healthy = self.monitor();
                if stopping() {
                    break;
                }
                self.emit(
                    "proxy_closed",
                    if healthy { "ok" } else { "failed" },
                    if healthy {
                        "socat_stopped"
                    } else {
                        "health_failure_threshold_reached"
                    },
                    self.cycle,
                );
            }
            if self.max_cycles > 0 && self.cycle >= self.max_cycles {
                break;
            }
            pause(self.retry);
        }
    }
}
impl Drop for Bridge {
    fn drop(&mut self) {
        self.stop_proxy();
        self.health.remove();
    }
}

fn main() {
    unsafe {
        libc::signal(libc::SIGTERM, stop as *const () as libc::sighandler_t);
        libc::signal(libc::SIGINT, stop as *const () as libc::sighandler_t);
    }
    let mut args: Vec<String> = env::args_os()
        .map(|arg| arg.to_string_lossy().into_owned())
        .collect();
    let health_name = args[0].ends_with("ticket-phone-bridge-health");
    args.remove(0);
    if health_name {
        let result = health(&args);
        if stopping() {
            let signal = STOP_SIGNAL.load(Ordering::Relaxed);
            unsafe {
                libc::signal(signal, libc::SIG_DFL);
                libc::raise(signal);
            }
        }
        process::exit(result);
    }
    match Bridge::new() {
        Ok(mut bridge) => bridge.run(),
        Err(error) => {
            eprintln!("ticket phone bridge failed: {error}");
            process::exit(2);
        }
    }
}
