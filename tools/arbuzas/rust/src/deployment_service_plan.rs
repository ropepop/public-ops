//! Pure service selection; Bash keeps its existing transports and effect ordering.
use std::io::{self, Write};

const ALL: &[&str] = &[
    "train_bot",
    "satiksme_bot",
    "satiksme_analyzer",
    "ticket_phone_bridge",
    "ticket_remote_spacetime_sidecar",
    "ticket_remote",
    "train_tunnel",
    "satiksme_tunnel",
    "ticket_remote_tunnel",
    "qbittorrent",
    "qbittorrent_housekeeper",
    "jellyfin",
    "meshcentral",
    "tiny_vless",
    "tuvuma",
    "tuvuma_tunnel",
];
const GROUPS: &[&[&str]] = &[
    &["train_bot", "train_tunnel"],
    &["satiksme_bot", "satiksme_analyzer", "satiksme_tunnel"],
    &["ticket_phone_bridge"],
    &[
        "ticket_phone_bridge",
        "ticket_remote_spacetime_sidecar",
        "ticket_remote",
        "ticket_remote_tunnel",
    ],
    &["qbittorrent", "qbittorrent_housekeeper"],
    &["jellyfin"],
    &["meshcentral"],
    &[],
    &["tuvuma", "tuvuma_tunnel"],
];
const BUILD: &[&str] = &[
    "train_bot",
    "satiksme_bot",
    "ticket_phone_bridge",
    "ticket_remote_spacetime_sidecar",
    "ticket_remote",
    "qbittorrent",
    "qbittorrent_housekeeper",
];
const PULL: &[&str] = &[
    "jellyfin",
    "meshcentral",
    "train_tunnel",
    "satiksme_tunnel",
    "ticket_remote_tunnel",
];
const DEFAULT_TUNNELS: &[&str] = &["train_tunnel", "satiksme_tunnel", "ticket_remote_tunnel"];

fn append(values: &mut Vec<&'static str>, added: &[&'static str]) {
    // ponytail: 16 services; use an ordered set only if the registry grows large.
    for value in added {
        if !values.contains(value) {
            values.push(value);
        }
    }
}

fn plan(args: &[String]) -> Result<String, String> {
    let profile = args.first().map(String::as_str).unwrap_or("");
    if !["fast", "standard", "full"].contains(&profile) {
        return Err(format!(
            "Unknown validation profile: {profile}; expected fast, standard, or full"
        ));
    }
    let targeted = args.len() > 1;
    let mut compose = Vec::new();
    let mut diagnostic = Vec::new();
    let mut validation = [0u8; 9];
    for service in &args[1..] {
        let (group, targets): (usize, &[&str]) = match service.as_str() {
            "train_bot" | "train_tunnel" => (0, GROUPS[0]),
            "satiksme_bot" | "satiksme_analyzer" | "satiksme_tunnel" => (1, GROUPS[1]),
            "ticket_phone_bridge" => (2, GROUPS[2]),
            "ticket_remote" if profile == "fast" => (3, &["ticket_remote"]),
            "ticket_remote" => (3, GROUPS[3]),
            "ticket_remote_spacetime_sidecar" if profile == "fast" => {
                (3, &["ticket_remote_spacetime_sidecar"])
            }
            "ticket_remote_spacetime_sidecar" => {
                (3, &["ticket_remote_spacetime_sidecar", "ticket_remote"])
            }
            "ticket_remote_tunnel" => (3, &["ticket_remote_tunnel"]),
            "qbittorrent" => (4, GROUPS[4]),
            "qbittorrent_housekeeper" => (4, &["qbittorrent_housekeeper"]),
            "jellyfin" => (5, GROUPS[5]),
            "meshcentral" => (6, GROUPS[6]),
            "tiny_vless" => (7, GROUPS[7]),
            "tuvuma" => (8, &["tuvuma"]),
            "tuvuma_tunnel" => (8, GROUPS[8]),
            _ => return Err(format!("Unknown service: {service}")),
        };
        append(&mut compose, targets);
        append(&mut diagnostic, GROUPS[group]);
        validation[group] = 1;
    }
    if !targeted {
        diagnostic = ALL
            .iter()
            .copied()
            .filter(|s| !["tiny_vless", "tuvuma", "tuvuma_tunnel"].contains(s))
            .collect();
    }
    let build: Vec<_> = if targeted {
        compose
            .iter()
            .copied()
            .filter(|s| BUILD.contains(s) || *s == "tuvuma")
            .collect()
    } else {
        BUILD.to_vec()
    };
    let pull: Vec<_> = if targeted {
        compose
            .iter()
            .copied()
            .filter(|s| PULL.contains(s) || *s == "tuvuma_tunnel")
            .collect()
    } else {
        PULL.to_vec()
    };
    let tunnels: Vec<_> = if targeted {
        compose
            .iter()
            .copied()
            .filter(|s| s.ends_with("_tunnel"))
            .collect()
    } else {
        DEFAULT_TUNNELS.to_vec()
    };
    let all: Vec<_> = ALL
        .iter()
        .copied()
        .filter(|s| !s.ends_with("_tunnel") && !["tiny_vless", "tuvuma"].contains(s))
        .collect();
    Ok(format!(
        "targeted\t{}\ncompose\t{}\ndiagnostic\t{}\nvalidation\t{}\nbuild\t{}\npull\t{}\ntunnels\t{}\nall\t{}\nall_tunnels\t{}\n",
        u8::from(targeted),
        compose.join(" "),
        diagnostic.join(" "),
        validation.map(|v| v.to_string()).join(" "),
        build.join(" "),
        pull.join(" "),
        tunnels.join(" "),
        all.join(" "),
        DEFAULT_TUNNELS.join(" "),
    ))
}

pub fn run(args: &[String]) -> ! {
    let code = match plan(args) {
        Ok(output) => {
            if io::stdout().lock().write_all(output.as_bytes()).is_ok() {
                0
            } else {
                1
            }
        }
        Err(error) => {
            eprintln!("{error}");
            2
        }
    };
    std::process::exit(code);
}
