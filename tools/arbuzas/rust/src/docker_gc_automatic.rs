//! Automatic-maintenance decisions. The caller retains SSH, GC and stamp writes.
use std::{
    fs,
    io::{BufRead, BufReader},
    path::Path,
};

const INVALID_INTERVAL: &str =
    "Cleanup warning: invalid automatic cleanup interval; the release remains successful";
const COOLDOWN_FAILED: &str = "Cleanup warning: automatic cleanup cooldown could not be checked; skipping cleanup without affecting the release";
const RECENT: &str = "Cleanup: automatic Docker/release cleanup already succeeded within 24 hours";
const INVALID_STATUS: &str = "Cleanup warning: automatic cleanup cooldown returned an invalid status; skipping cleanup without affecting the release";
const APPLY: &str = "Cleanup: applying unused-image, old-release, and seven-day build-cache policy";
const STAMP_FAILED: &str =
    "Cleanup warning: cleanup succeeded but its cooldown marker could not be written";

fn digits(value: &str) -> bool {
    !value.is_empty() && value.bytes().all(|b| b.is_ascii_digit())
}

fn result(value: &str) -> Result<bool, String> {
    match value {
        "ok" => Ok(true),
        "failed" => Ok(false),
        _ => Err("automatic-gc-policy result must be ok or failed".into()),
    }
}

pub fn policy(args: &[String]) -> Result<(), String> {
    let words: Vec<_> = args.iter().map(String::as_str).collect();
    let (next, message) = match words.as_slice() {
        ["interval", value] if digits(value) => ("check", String::new()),
        ["interval", _] => ("skip", INVALID_INTERVAL.into()),
        ["cooldown", outcome, status] => {
            if !result(outcome)? { ("skip", COOLDOWN_FAILED.into()) }
            else if *status == "recent" { ("skip", RECENT.into()) }
            else if *status == "due" { ("apply", APPLY.into()) }
            else { ("skip", INVALID_STATUS.into()) }
        }
        ["applied", outcome, host] => {
            if result(outcome)? { ("stamp", String::new()) }
            else { ("skip", format!("Cleanup warning: Docker/release cleanup failed on {host}, but the release remains successful")) }
        }
        ["stamped", outcome] => ("done", if result(outcome)? { String::new() } else { STAMP_FAILED.into() }),
        _ => return Err("automatic-gc-policy requires interval VALUE; cooldown ok|failed STATUS; applied ok|failed HOST; or stamped ok|failed".into()),
    };
    println!("{next}\t{message}");
    Ok(())
}

fn stamp(path: &Path) -> String {
    // Match `-f && ! -L`, and read's failure on an unterminated first line.
    if !fs::symlink_metadata(path).is_ok_and(|m| m.is_file()) {
        return "0".into();
    }
    let Ok(file) = fs::File::open(path) else {
        return "0".into();
    };
    let mut line = Vec::new();
    if BufReader::new(file).read_until(b'\n', &mut line).is_err() || line.last() != Some(&b'\n') {
        return "0".into();
    }
    line.pop();
    // The supported hosts use Bash 3 on macOS and Bash 5 on Linux.
    #[cfg(target_os = "macos")]
    if let Some(nul) = line.iter().position(|b| *b == 0) {
        line.truncate(nul);
    }
    #[cfg(not(target_os = "macos"))]
    line.retain(|b| *b != 0);
    let line = String::from_utf8_lossy(&line);
    let value = line.trim_matches([' ', '\t']);
    if digits(value) {
        value.into()
    } else {
        "0".into()
    }
}

fn integer(value: &str) -> Option<i64> {
    let (negative, value) = if let Some(value) = value.strip_prefix('-') {
        (true, value)
    } else {
        (false, value.strip_prefix('+').unwrap_or(value))
    };
    if !digits(value) {
        return None;
    }
    let base = if value.starts_with('0') { 8u64 } else { 10u64 };
    let mut parsed = 0u64;
    for digit in value.bytes() {
        let digit = (digit - b'0') as u64;
        if digit >= base {
            return None;
        }
        parsed = parsed.wrapping_mul(base).wrapping_add(digit);
    }
    Some(if negative {
        parsed.wrapping_neg() as i64
    } else {
        parsed as i64
    })
}

pub fn due(args: &[String]) -> Result<(), String> {
    let [path, now, interval] = args else {
        return Err("automatic-gc-due requires STAMP_FILE NOW INTERVAL".into());
    };
    let last = stamp(Path::new(path));
    match (integer(now), integer(&last), integer(interval)) {
        (Some(now), Some(last), Some(interval)) => println!(
            "{}",
            if now.wrapping_sub(last) >= interval {
                "due"
            } else {
                "recent"
            }
        ),
        _ => {
            // Legacy bad octal also skipped cleanup; only its Bash-specific diagnostic changes.
            eprintln!(
                "Cleanup warning: invalid automatic cleanup arithmetic; skipping cleanup without affecting the release"
            );
            println!("recent");
        }
    }
    Ok(())
}
