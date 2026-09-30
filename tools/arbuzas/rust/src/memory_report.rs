use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    env, fs,
    io::{self, Write},
    os::unix::fs::PermissionsExt,
    path::Path,
    process,
};

const HELP: &str = "Report Linux host memory pressure from /proc/meminfo, separating reclaimable cache.\n\nOptions:\n  --meminfo PATH        Procfs meminfo file (default: /proc/meminfo)\n  --source-label LABEL  Source label (default: meminfo path)\n  --format FORMAT       text, json, or prometheus (default: text)\n  --json                Shortcut for --format json\n  --write-dir PATH      Write latest.json, latest.txt, and latest.prom\n  -h, --help            Show this help\n";

fn report(text: &str, source: &str) -> Result<Value, String> {
    let mut values = BTreeMap::new();
    for line in text.lines() {
        let Some((key, raw)) = line.split_once(':') else {
            continue;
        };
        let parts: Vec<_> = raw.split_whitespace().collect();
        if (parts.len() == 1 || parts.len() == 2 && parts[1] == "kB")
            && parts[0].bytes().all(|c| c.is_ascii_digit())
            && let Ok(value) = parts[0].parse::<u64>()
        {
            values.insert(key, value);
        }
    }
    let required = |key| {
        values
            .get(key)
            .copied()
            .ok_or_else(|| format!("/proc/meminfo is missing required key: {key}"))
    };
    let total = required("MemTotal")?;
    let free = required("MemFree")?;
    if total == 0 {
        return Err("MemTotal must be greater than zero".into());
    }
    let value = |key| values.get(key).copied().unwrap_or(0);
    let buffers = value("Buffers");
    let cached = value("Cached");
    let reclaimable = value("SReclaimable");
    let sum = |a: u64, b: u64| {
        a.checked_add(b)
            .ok_or("meminfo value exceeds supported range".to_string())
    };
    let cache = sum(sum(buffers, cached)?, reclaimable)?;
    let (available, available_source) = match values.get("MemAvailable") {
        Some(&available) => (available, "MemAvailable"),
        None => (
            sum(free, cache)?,
            "MemFree + Buffers + Cached + SReclaimable fallback",
        ),
    };
    let anon = match values.get("AnonPages") {
        Some(&anon) => anon,
        None => sum(value("Active(anon)"), value("Inactive(anon)"))?,
    };
    let pressure = total.saturating_sub(available);
    let provider = total.saturating_sub(free).saturating_sub(buffers);
    let nonfree = total.saturating_sub(free);
    let cached_slab = sum(cached, reclaimable)?;
    let used = total.saturating_sub(free).saturating_sub(cache);
    let swap_total = value("SwapTotal");
    let swap_free = value("SwapFree");
    let swap_used = swap_total.saturating_sub(swap_free);
    let percent = |value: u64| value as f64 * 100.0 / total as f64;
    Ok(json!({
        "source": source,
        "formulas": {
            "real_pressure": "(MemTotal - MemAvailable) / MemTotal",
            "provider_like": "(MemTotal - MemFree - Buffers) / MemTotal",
            "literal_nonfree": "(MemTotal - MemFree) / MemTotal",
            "reclaimable_cache": "(Buffers + Cached + SReclaimable) / MemTotal",
        },
        "available_source": available_source,
        "total_kb": total, "free_kb": free, "available_kb": available,
        "buffers_kb": buffers, "cached_kb": cached, "sreclaimable_kb": reclaimable,
        "slab_kb": value("Slab"), "anon_kb": anon,
        "real_pressure_kb": pressure, "real_pressure_pct": percent(pressure),
        "provider_like_kb": provider, "provider_like_pct": percent(provider),
        "literal_nonfree_kb": nonfree, "literal_nonfree_pct": percent(nonfree),
        "reclaimable_cache_kb": cache, "reclaimable_cache_pct": percent(cache),
        "cached_and_slab_reclaimable_kb": cached_slab, "cached_and_slab_reclaimable_pct": percent(cached_slab),
        "used_excluding_reclaimable_kb": used, "used_excluding_reclaimable_pct": percent(used),
        "available_pct": percent(available),
        "swap_total_kb": swap_total, "swap_free_kb": swap_free, "swap_used_kb": swap_used,
        "swap_used_pct": if swap_total > 0 { swap_used as f64 * 100.0 / swap_total as f64 } else { 0.0 },
    }))
}

fn format_text(report: &Value) -> String {
    let number = |key: &str| report[key].as_f64().unwrap();
    let mib = |key: &str| {
        let digits = format!("{:.0}", number(key) / 1024.0);
        let mut grouped = String::new();
        for (i, digit) in digits.chars().enumerate() {
            if i > 0 && (digits.len() - i) % 3 == 0 {
                grouped.push(',');
            }
            grouped.push(digit);
        }
        format!("{grouped} MiB")
    };
    let swap = if number("swap_total_kb") > 0.0 {
        format!("{} ({:.1}%)", mib("swap_used_kb"), number("swap_used_pct"))
    } else {
        "0 MiB".to_string()
    };
    format!(
        "Memory source: {}\nSource of truth: {:.1}% real pressure ({} of {}) using {}\nProvider-style cached-inclusive line: {:.1}% ({})\nCached/reclaimable shown separately: {:.1}% ({})\n\nBreakdown:\n  Total: {}\n  Available: {}\n  Free: {}\n  Buffers: {}\n  Cached: {}\n  Reclaimable slab: {}\n  Anonymous/application pages: {}\n  Swap used: {}\n\nFormulas:\n  Real pressure: {}\n  Provider-style comparison: {}\n",
        report["source"].as_str().unwrap(),
        number("real_pressure_pct"),
        mib("real_pressure_kb"),
        mib("total_kb"),
        report["available_source"].as_str().unwrap(),
        number("provider_like_pct"),
        mib("provider_like_kb"),
        number("reclaimable_cache_pct"),
        mib("reclaimable_cache_kb"),
        mib("total_kb"),
        mib("available_kb"),
        mib("free_kb"),
        mib("buffers_kb"),
        mib("cached_kb"),
        mib("sreclaimable_kb"),
        mib("anon_kb"),
        swap,
        report["formulas"]["real_pressure"].as_str().unwrap(),
        report["formulas"]["provider_like"].as_str().unwrap(),
    )
}

fn format_prometheus(report: &Value) -> String {
    let mut output = "# HELP arbuzas_memory_real_pressure_percent Corrected memory pressure using MemAvailable.\n".to_string();
    for (metric, key, percent) in [
        ("real_pressure_percent", "real_pressure_pct", true),
        ("provider_like_percent", "provider_like_pct", true),
        ("reclaimable_cache_percent", "reclaimable_cache_pct", true),
        ("available_percent", "available_pct", true),
        ("real_pressure_bytes", "real_pressure_kb", false),
        ("available_bytes", "available_kb", false),
        ("reclaimable_cache_bytes", "reclaimable_cache_kb", false),
        ("total_bytes", "total_kb", false),
        ("provider_like_bytes", "provider_like_kb", false),
    ] {
        let value = if percent {
            format!("{:.6}", report[key].as_f64().unwrap())
        } else {
            (u128::from(report[key].as_u64().unwrap()) * 1024).to_string()
        };
        output.push_str(&format!(
            "# TYPE arbuzas_memory_{metric} gauge\narbuzas_memory_{metric} {value}\n"
        ));
    }
    output
}

fn format_json(report: &Value) -> String {
    let mut output = String::new();
    for character in serde_json::to_string_pretty(report).unwrap().chars() {
        if character.is_ascii() {
            output.push(character);
        } else {
            for unit in character.encode_utf16(&mut [0; 2]) {
                output.push_str(&format!("\\u{unit:04x}"));
            }
        }
    }
    output.push('\n');
    output
}

fn write_atomic(path: &Path, content: &str) -> io::Result<()> {
    fs::create_dir_all(path.parent().unwrap())?;
    let temporary = path.with_file_name(format!(
        ".{}.{}.tmp",
        path.file_name().unwrap().to_string_lossy(),
        process::id()
    ));
    let result = (|| {
        fs::write(&temporary, content)?;
        fs::set_permissions(&temporary, fs::Permissions::from_mode(0o644))?;
        fs::rename(&temporary, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn run() -> Result<(), (i32, String)> {
    let mut options = BTreeMap::from([
        ("--meminfo", "/proc/meminfo".to_string()),
        ("--source-label", String::new()),
        ("--format", "text".to_string()),
        ("--write-dir", String::new()),
    ]);
    let mut json = false;
    let mut args = env::args().skip(1);
    while let Some(arg) = args.next() {
        if arg == "--help" || arg == "-h" {
            print!("{HELP}");
            return Ok(());
        }
        if arg == "--json" {
            json = true;
            continue;
        }
        let (key, inline) = arg
            .split_once('=')
            .map_or((arg.as_str(), None), |(key, value)| {
                (key, Some(value.to_string()))
            });
        let Some(slot) = options.get_mut(key) else {
            return Err((2, format!("unrecognized arguments: {arg}")));
        };
        *slot = inline
            .or_else(|| args.next().filter(|next| !next.starts_with("--")))
            .ok_or_else(|| (2, format!("argument {key}: expected one argument")))?;
    }
    let format = options["--format"].as_str();
    if !["text", "json", "prometheus"].contains(&format) {
        return Err((2, format!("argument --format: invalid choice: {format}")));
    }
    let meminfo = &options["--meminfo"];
    let source = if options["--source-label"].is_empty() {
        meminfo
    } else {
        &options["--source-label"]
    };
    let failure = |message| (1, format!("memory-report failed: {message}"));
    let data = fs::read_to_string(meminfo).map_err(|e| failure(format!("{meminfo}: {e}")))?;
    let report = report(&data, source).map_err(failure)?;
    let json_output = format_json(&report);
    let text_output = format_text(&report);
    let prometheus = format_prometheus(&report);
    if !options["--write-dir"].is_empty() {
        for (name, content) in [
            ("latest.json", &json_output),
            ("latest.txt", &text_output),
            ("latest.prom", &prometheus),
        ] {
            write_atomic(&Path::new(&options["--write-dir"]).join(name), content)
                .map_err(|e| failure(e.to_string()))?;
        }
    }
    let output = if json || format == "json" {
        &json_output
    } else if format == "prometheus" {
        &prometheus
    } else {
        &text_output
    };
    io::stdout()
        .write_all(output.as_bytes())
        .map_err(|e| failure(e.to_string()))
}

fn main() {
    if let Err((status, message)) = run() {
        eprintln!("{message}");
        process::exit(status);
    }
}
