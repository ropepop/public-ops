use regex::Regex;
use serde_json::Value;
use std::{env, fs, path::PathBuf, process::Command, thread, time::Duration};

type Result<T> = std::result::Result<T, String>;

fn command(program: &str, args: &[&str]) -> Result<(bool, String)> {
    let output = Command::new(program)
        .args(args)
        .output()
        .map_err(|_| format!("{program}_unavailable"))?;
    Ok((
        output.status.success(),
        String::from_utf8_lossy(&output.stdout).into_owned(),
    ))
}

fn required(program: &str, args: &[&str]) -> Result<String> {
    let (success, output) = command(program, args)?;
    if success {
        Ok(output)
    } else {
        Err(format!("{program}_failed"))
    }
}

fn succeeds(program: &str, args: &[&str]) -> bool {
    command(program, args).is_ok_and(|(success, _)| success)
}

fn setting(name: &str, default: &str, pattern: &str) -> Result<String> {
    let value = env::var(name)
        .ok()
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| default.into());
    if Regex::new(pattern).unwrap().is_match(&value) {
        Ok(value)
    } else {
        Err(format!("invalid_{name}"))
    }
}

fn decimal(value: &str, allow_zero: bool) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit()) && (allow_zero || value != "0")
}

struct Limiter {
    container: String,
    rate: String,
    burst: String,
    latency: String,
    ifb: String,
    sys_net: PathBuf,
    qdisc: Regex,
}

impl Limiter {
    fn new() -> Result<Self> {
        let container = setting("CONTAINER", "tiny-vless-3xui", r"\A[A-Za-z0-9_.-]+\z")?;
        let rate = setting("RATE", "100mbit", r"\A[1-9][0-9]*(kbit|mbit|gbit)\z")?;
        let burst = setting("BURST", "2mb", r"\A[1-9][0-9]*(kb|mb)\z")?;
        let latency = setting("LATENCY", "50ms", r"\A[1-9][0-9]*(us|ms|s)\z")?;
        let ifb = setting("IFB_IF", "ifb-tinyvless", r"\A[A-Za-z0-9_.-]+\z")?;
        let sys_net = PathBuf::from(
            env::var("SYS_CLASS_NET_ROOT")
                .ok()
                .filter(|value| !value.is_empty())
                .unwrap_or_else(|| "/sys/class/net".into()),
        );
        if !sys_net.is_absolute() {
            return Err("invalid_SYS_CLASS_NET_ROOT".into());
        }
        let qdisc = Regex::new(&format!(
            "(?i)qdisc tbf .* root .*rate {rate} .*burst {burst} .*lat {latency}"
        ))
        .unwrap();
        Ok(Self {
            container,
            rate,
            burst,
            latency,
            ifb,
            sys_net,
            qdisc,
        })
    }

    fn veth(&self) -> Result<String> {
        let mut ready = false;
        for _ in 0..60 {
            if command(
                "docker",
                &["inspect", "--format", "{{.State.Pid}}", &self.container],
            )
            .is_ok_and(|(_, output)| decimal(output.trim_end_matches('\n'), false))
            {
                ready = true;
                break;
            }
            thread::sleep(Duration::from_secs(1));
        }
        if !ready {
            return Err("container_not_running".into());
        }
        let (_, output) = command(
            "docker",
            &[
                "exec",
                &self.container,
                "sh",
                "-c",
                "cat /sys/class/net/eth0/iflink",
            ],
        )?;
        let iflink = output.trim_end_matches('\n');
        if !decimal(iflink, true) {
            return Err("container_iflink_invalid".into());
        }
        let mut entries: Vec<_> = fs::read_dir(&self.sys_net)
            .map_err(|_| "sys_net_unreadable")?
            .filter_map(|entry| entry.ok())
            .collect();
        entries.sort_by_key(|entry| entry.file_name());
        for entry in entries {
            let path = entry.path().join("ifindex");
            if !path.is_file() {
                continue;
            }
            // Match the shell's command substitution: only trailing newlines are removed.
            if fs::read_to_string(path)
                .map_err(|_| "ifindex_unreadable")?
                .trim_end_matches('\n')
                == iflink
            {
                let name = entry.file_name().into_string().map_err(|_| "unsafe_veth")?;
                if ["eth0", "tailscale0", "lo", &self.ifb].contains(&name.as_str())
                    || name.is_empty()
                    || !name
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || b"_.-".contains(&byte))
                {
                    return Err("unsafe_veth".into());
                }
                return Ok(name);
            }
        }
        Err("container_veth_not_found".into())
    }

    fn qdisc(&self, device: &str) -> Result<String> {
        required("tc", &["qdisc", "show", "dev", device])
    }

    fn qdisc_matches(&self, device: &str) -> bool {
        self.qdisc(device)
            .is_ok_and(|output| self.qdisc.is_match(&output))
    }

    fn ingress_matches(&self, veth: &str) -> bool {
        self.qdisc(veth)
            .is_ok_and(|output| output.contains("qdisc ingress ffff:"))
            && command(
                "tc",
                &["-j", "filter", "show", "dev", veth, "parent", "ffff:"],
            )
            .is_ok_and(|(_, output)| filter_matches(&output, &self.ifb))
    }

    fn healthy(&self, veth: &str) -> bool {
        self.qdisc_matches(veth) && self.ingress_matches(veth) && self.qdisc_matches(&self.ifb)
    }

    fn ensure_tbf(&self, device: &str) -> Result<()> {
        if self.qdisc_matches(device) {
            return Ok(());
        }
        let tail = [
            "dev",
            device,
            "root",
            "tbf",
            "rate",
            &self.rate,
            "burst",
            &self.burst,
            "latency",
            &self.latency,
        ];
        let change: Vec<_> = ["qdisc", "change"]
            .into_iter()
            .chain(tail.iter().copied())
            .collect();
        if self.qdisc(device).is_ok_and(|output| {
            Regex::new(r"(?im)^qdisc tbf .* root")
                .unwrap()
                .is_match(&output)
        }) && succeeds("tc", &change)
        {
            return Ok(());
        }
        let _ = command("tc", &["qdisc", "del", "dev", device, "root"]);
        let add: Vec<_> = ["qdisc", "add"]
            .into_iter()
            .chain(tail.iter().copied())
            .collect();
        required("tc", &add)?;
        Ok(())
    }

    fn ensure_ingress(&self, veth: &str) -> Result<()> {
        if self.ingress_matches(veth) {
            return Ok(());
        }
        let _ = command("tc", &["qdisc", "del", "dev", veth, "ingress"]);
        required(
            "tc",
            &["qdisc", "add", "dev", veth, "handle", "ffff:", "ingress"],
        )?;
        required(
            "tc",
            &[
                "filter", "add", "dev", veth, "parent", "ffff:", "protocol", "all", "prio", "1",
                "matchall", "action", "mirred", "egress", "redirect", "dev", &self.ifb,
            ],
        )?;
        Ok(())
    }

    fn run(&self, check: bool) -> Result<()> {
        let veth = self.veth()?;
        if !check {
            required("modprobe", &["ifb", "numifbs=4"])?;
            if !succeeds("ip", &["link", "show", "dev", &self.ifb]) {
                required("ip", &["link", "add", &self.ifb, "type", "ifb"])?;
            }
            required("ip", &["link", "set", "dev", &self.ifb, "up"])?;
        }
        if self.healthy(&veth) {
            return Ok(());
        }
        if check {
            return Err("rate_limit_unhealthy".into());
        }
        self.ensure_tbf(&veth)?;
        self.ensure_ingress(&veth)?;
        self.ensure_tbf(&self.ifb)?;
        if self.healthy(&veth) {
            Ok(())
        } else {
            Err("rate_limit_unhealthy".into())
        }
    }
}

fn filter_matches(output: &str, ifb: &str) -> bool {
    let Ok(Value::Array(rows)) = serde_json::from_str::<Value>(output) else {
        return false;
    };
    if rows.len() != 2
        || rows.iter().any(|row| {
            row.get("protocol") != Some(&Value::from("all"))
                || row.get("pref") != Some(&Value::from(1))
                || row.get("kind") != Some(&Value::from("matchall"))
                || row.get("chain") != Some(&Value::from(0))
        })
    {
        return false;
    }
    let detailed: Vec<_> = rows
        .iter()
        .filter_map(|row| row.get("options").filter(|v| v.is_object()))
        .collect();
    if detailed.len() != 1 {
        return false;
    }
    let Some(actions) = detailed[0].get("actions").and_then(Value::as_array) else {
        return false;
    };
    if actions.len() != 1 {
        return false;
    }
    let action = &actions[0];
    action.get("order") == Some(&Value::from(1))
        && action.get("kind") == Some(&Value::from("mirred"))
        && action.get("mirred_action") == Some(&Value::from("redirect"))
        && action.get("direction") == Some(&Value::from("egress"))
        && action.get("to_dev") == Some(&Value::from(ifb))
        && action.pointer("/control_action/type") == Some(&Value::from("stolen"))
}

fn abuse_blocks() -> Result<()> {
    let chain = "TINYVLESS-FILTER";
    let source = "172.30.77.2/32";
    let _ = command("iptables", &["-w", "-N", chain]);
    required("iptables", &["-w", "-F", chain])?;
    while succeeds("iptables", &["-w", "-C", "DOCKER-USER", "-j", chain]) {
        required("iptables", &["-w", "-D", "DOCKER-USER", "-j", chain])?;
    }
    required("iptables", &["-w", "-I", "DOCKER-USER", "1", "-j", chain])?;
    required(
        "iptables",
        &[
            "-w",
            "-A",
            chain,
            "-s",
            source,
            "-p",
            "tcp",
            "-m",
            "multiport",
            "--dports",
            "25,465,587",
            "-j",
            "REJECT",
            "--reject-with",
            "tcp-reset",
        ],
    )?;
    for destination in [
        "0.0.0.0/8",
        "10.0.0.0/8",
        "100.64.0.0/10",
        "127.0.0.0/8",
        "169.254.0.0/16",
        "172.16.0.0/12",
        "192.0.0.0/24",
        "192.0.2.0/24",
        "192.168.0.0/16",
        "198.18.0.0/15",
        "198.51.100.0/24",
        "203.0.113.0/24",
        "224.0.0.0/4",
        "240.0.0.0/4",
    ] {
        required(
            "iptables",
            &[
                "-w",
                "-A",
                chain,
                "-s",
                source,
                "-d",
                destination,
                "-j",
                "REJECT",
            ],
        )?;
    }
    required("iptables", &["-w", "-A", chain, "-j", "RETURN"])?;
    Ok(())
}

fn main() {
    let args: Vec<_> = env::args().skip(1).collect();
    let result = match args.as_slice() {
        [mode] if mode == "rate-limit" => Limiter::new().and_then(|limiter| limiter.run(false)),
        [mode, check] if mode == "rate-limit" && check == "--check" => {
            Limiter::new().and_then(|limiter| limiter.run(true))
        }
        [mode] if mode == "abuse-blocks" => abuse_blocks(),
        [help] if help == "--help" => {
            println!("tiny-vless-host-policy rate-limit [--check] | abuse-blocks");
            Ok(())
        }
        _ => Err("invalid_arguments".into()),
    };
    if let Err(error) = result {
        eprintln!("tiny_vless_host_policy={error}");
        std::process::exit(1);
    }
}
