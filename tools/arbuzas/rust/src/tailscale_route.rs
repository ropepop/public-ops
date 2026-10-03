//! Decisions for the existing Tailscale publication and rollback adapters.
use serde_json::{Map, Value, json};
use std::{
    env, fs,
    io::{self, Read},
};
type Result<T> = std::result::Result<T, String>;

fn load(path: &str) -> Result<Value> {
    let raw = if path == "-" {
        let mut raw = String::new();
        io::stdin()
            .read_to_string(&mut raw)
            .map_err(|e| e.to_string())?;
        raw
    } else {
        fs::read_to_string(path).map_err(|e| e.to_string())?
    };
    let value: Value = serde_json::from_str(&raw).map_err(|_| "invalid Tailscale Serve JSON")?;
    if !value.is_object() {
        return Err("invalid Tailscale Serve document".into());
    }
    for key in ["TCP", "Web"] {
        if value.get(key).is_some_and(|v| !v.is_object()) {
            return Err(format!("invalid Tailscale Serve {key} map"));
        }
    }
    Ok(value)
}
fn entries<'a>(doc: &'a Value, key: &str) -> impl Iterator<Item = (&'a String, &'a Value)> {
    doc.get(key)
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
}
fn view(doc: &Value, port: &str) -> Value {
    json!({"tcp": doc["TCP"][port], "web": entries(doc, "Web")
        .filter(|(key,_)| key.rsplit(':').next() == Some(port))
        .map(|(k,v)|(k.clone(),v.clone())).collect::<Map<_,_>>()})
}
fn others(doc: &Value, port: &str) -> Value {
    json!({"other": doc.as_object().unwrap().iter()
        .filter(|(k,_)| k.as_str() != "TCP" && k.as_str() != "Web")
        .map(|(k,v)|(k.clone(),v.clone())).collect::<Map<_,_>>(),
        "tcp": entries(doc,"TCP").filter(|(k,_)| k.as_str() != port)
            .map(|(k,v)|(k.clone(),v.clone())).collect::<Map<_,_>>(),
        "web": entries(doc,"Web").filter(|(k,_)| k.rsplit(':').next() != Some(port))
            .map(|(k,v)|(k.clone(),v.clone())).collect::<Map<_,_>>()})
}
fn state(doc: &Value, port: &str, hostname: &str, target: &str) -> &'static str {
    let route = view(doc, port);
    let web = route["web"].as_object().unwrap();
    if route["tcp"].is_null() && web.is_empty() {
        "absent"
    } else if route["tcp"] == json!({"HTTPS":true})
        && web.len() == 1
        && route["web"][format!("{hostname}:{port}")]["Handlers"]["/"]["Proxy"] == target
    {
        "exact"
    } else {
        "conflict"
    }
}
fn require(ok: bool, message: &str) -> Result<()> {
    if ok { Ok(()) } else { Err(message.into()) }
}
fn run() -> Result<()> {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.first().is_some_and(|a| a == "--help") {
        println!(
            "arbuzas-tailscale-route classify|exact|absent PORT HOST TARGET FILE; pre|post|remove SERVICE PORT HOST TARGET BEFORE AFTER [OWNED]"
        );
        return Ok(());
    }
    if args.len() < 5 {
        return Err("usage: arbuzas-tailscale-route classify|exact|absent PORT HOST TARGET FILE; pre|post|remove SERVICE PORT HOST TARGET BEFORE AFTER [OWNED]".into());
    }
    let command = args[0].as_str();
    let checking = matches!(command, "pre" | "post" | "remove" | "validate");
    let start = if checking { 2 } else { 1 };
    if args.len() != start + 4 + usize::from(checking) + usize::from(command == "remove") {
        return Err("invalid Tailscale route arguments".into());
    }
    let (port, host, target) = (&args[start], &args[start + 1], &args[start + 2]);
    require(
        port.parse::<u16>().is_ok_and(|p| p > 0),
        "invalid Tailscale port",
    )?;
    require(
        !host.is_empty()
            && host
                .bytes()
                .all(|c| c.is_ascii_alphanumeric() || b".-".contains(&c)),
        "invalid Tailscale hostname",
    )?;
    require(
        target
            .strip_prefix("http://127.0.0.1:")
            .is_some_and(|p| p.parse::<u16>().is_ok_and(|p| p > 0)),
        "invalid loopback target",
    )?;
    let before = load(&args[start + 3])?;
    if !checking {
        let state = state(&before, port, host, target);
        return match command {
            "classify" => {
                println!("{state}");
                Ok(())
            }
            "exact" => require(
                state == "exact",
                "Tailscale route is not the exact managed route",
            ),
            "absent" => require(state == "absent", "Tailscale route is not absent"),
            _ => Err("unknown Tailscale route command".into()),
        };
    }
    let service = args[1].as_str();
    require(
        matches!(service, "qbittorrent" | "jellyfin"),
        "unknown Tailscale route service",
    )?;
    if command == "validate" {
        require(
            view(&before, "10000") != json!({"tcp":null,"web":{}}),
            "existing Tailscale Serve HTTPS :10000 is missing",
        )?;
        if service == "jellyfin" {
            let existing = &args[start + 4];
            require(
                !["443", "10000", existing.as_str()].contains(&port.as_str()),
                "Jellyfin uses a forbidden or occupied Tailscale port",
            )?;
            require(
                view(&before, existing) != json!({"tcp":null,"web":{}}),
                "existing qBittorrent Tailscale route is missing",
            )?;
            return require(
                state(&before, port, host, target) == "exact",
                "Jellyfin Tailscale route is not the exact managed HTTPS route",
            );
        }
        return require(
            before["TCP"][port]["HTTPS"] == true
                && before["Web"][format!("{host}:{port}")]["Handlers"]["/"]["Proxy"]
                    == target.as_str(),
            "qBittorrent Tailscale HTTPS route does not match the expected target",
        );
    }
    let after = load(&args[start + 4])?;
    if service == "jellyfin" {
        require(
            others(&before, port) == others(&after, port),
            "a non-target Tailscale Serve route changed",
        )?;
    } else {
        require(
            view(&before, "10000") == view(&after, "10000"),
            "Tailscale Serve :10000 changed",
        )?;
    }
    match command {
        "pre" => {
            if service == "qbittorrent" {
                require(
                    view(&after, "10000") != json!({"tcp":null,"web":{}}),
                    "the existing HTTPS :10000 service is missing",
                )?;
            }
            require(
                view(&before, port) == view(&after, port),
                "target Tailscale Serve route changed during preflight",
            )?;
            require(
                state(&after, port, host, target) != "conflict",
                "refusing to overwrite conflicting Tailscale Serve route",
            )
        }
        "post" => {
            if service == "jellyfin" {
                require(
                    state(&after, port, host, target) == "exact",
                    "Jellyfin Tailscale route is not the exact managed HTTPS route",
                )
            } else {
                require(
                    after["TCP"][port]["HTTPS"] == true
                        && after["Web"][format!("{host}:{port}")]["Handlers"]["/"]["Proxy"]
                            == target.as_str(),
                    "qBittorrent Tailscale HTTPS route does not match the expected target",
                )
            }
        }
        "remove" => {
            let owned = &args[start + 5];
            require(owned == "0" || owned == "1", "invalid route ownership")?;
            if owned == "1" {
                require(
                    state(&after, port, host, target) == "absent",
                    "Tailscale route remained after rollback",
                )
            } else {
                require(
                    view(&before, port) == view(&after, port),
                    "Tailscale route changed during ownership-preserving rollback",
                )
            }
        }
        _ => unreachable!(),
    }
}
fn main() {
    if let Err(error) = run() {
        eprintln!("{error}");
        std::process::exit(1);
    }
}
