use serde_json::Value;
use std::{fs, os::unix::fs::PermissionsExt, process::Command};

#[test]
fn memory_report_cli_preserves_outputs_and_failed_runs_preserve_snapshots() {
    let directory =
        std::env::temp_dir().join(format!("arbuzas-memory-report-test-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let meminfo = directory.join("meminfo");
    let reports = directory.join("reports");
    let sample = "MemTotal: 4015944 kB\nMemFree: 598348 kB\nMemAvailable: 2913588 kB\nBuffers: 178464 kB\nCached: 2133912 kB\nSReclaimable: 314036 kB\nAnonPages: 627172 kB\nSwapTotal: 0 kB\n";
    fs::write(&meminfo, sample).unwrap();
    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_arbuzas-memory-report"))
            .args([
                "--meminfo",
                meminfo.to_str().unwrap(),
                "--source-label",
                "example.invalid sample",
            ])
            .args(args)
            .output()
            .unwrap()
    };

    let result = run(&["--json", "--write-dir", reports.to_str().unwrap()]);
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["source"], "example.invalid sample");
    assert_eq!(report["real_pressure_kb"], 1_102_356);
    assert_eq!(report["provider_like_kb"], 3_239_132);
    assert_eq!(report["reclaimable_cache_kb"], 2_626_412);
    assert_eq!(report["available_source"], "MemAvailable");
    assert_eq!(
        report["formulas"]["real_pressure"],
        "(MemTotal - MemAvailable) / MemTotal"
    );
    assert_eq!(
        (report["real_pressure_pct"].as_f64().unwrap() * 10.0).round(),
        274.0
    );
    assert_eq!(
        fs::read(reports.join("latest.json")).unwrap(),
        result.stdout
    );
    let text = run(&[]);
    assert!(text.status.success());
    assert_eq!(fs::read(reports.join("latest.txt")).unwrap(), text.stdout);
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(text.contains("27.4% real pressure (1,077 MiB of 3,922 MiB)"));
    assert!(text.contains("Provider-style cached-inclusive line: 80.7% (3,163 MiB)"));
    assert!(text.contains("Cached/reclaimable shown separately: 65.4% (2,565 MiB)"));
    let prometheus = run(&["--format=prometheus"]);
    assert!(prometheus.status.success());
    assert_eq!(
        fs::read(reports.join("latest.prom")).unwrap(),
        prometheus.stdout
    );
    assert!(
        String::from_utf8(prometheus.stdout)
            .unwrap()
            .contains("arbuzas_memory_total_bytes 4112326656\n")
    );
    for name in ["latest.json", "latest.txt", "latest.prom"] {
        assert_eq!(
            fs::metadata(reports.join(name))
                .unwrap()
                .permissions()
                .mode()
                & 0o777,
            0o644
        );
    }
    assert_eq!(fs::read_dir(&reports).unwrap().count(), 3);

    fs::write(&meminfo, "MemTotal: 4096 kB\nMemFree: 512 kB\nBuffers: 256 kB\nCached: 1024 kB\nSReclaimable: 256 kB\nActive(anon): 100 kB\nInactive(anon): 200 kB\nSwapTotal: 2048 kB\nSwapFree: 1024 kB\n").unwrap();
    let fallback = run(&[
        "--format",
        "prometheus",
        "--json",
        "--write-dir",
        reports.to_str().unwrap(),
    ]);
    assert!(fallback.status.success());
    let report: Value = serde_json::from_slice(&fallback.stdout).unwrap();
    assert_eq!(report["available_kb"], 2048);
    assert_eq!(report["real_pressure_pct"], 50.0);
    assert_eq!(report["anon_kb"], 300);
    assert_eq!(report["swap_used_pct"], 50.0);
    assert_eq!(
        report["available_source"],
        "MemFree + Buffers + Cached + SReclaimable fallback"
    );
    assert!(
        String::from_utf8(run(&[]).stdout)
            .unwrap()
            .contains("Swap used: 1 MiB (50.0%)")
    );
    assert_eq!(
        fs::read(reports.join("latest.json")).unwrap(),
        fallback.stdout
    );

    for (input, message) in [
        (
            "MemTotal: garbage kB\nMemFree: 4 kB\n",
            "missing required key: MemTotal",
        ),
        (
            "MemTotal: 0 kB\nMemFree: 0 kB\n",
            "MemTotal must be greater than zero",
        ),
        (
            "MemTotal: 1024 kB\nMemFree: -1 kB\n",
            "missing required key: MemFree",
        ),
    ] {
        fs::write(&meminfo, input).unwrap();
        let failed = run(&["--write-dir", reports.to_str().unwrap()]);
        assert_eq!(failed.status.code(), Some(1));
        assert!(failed.stdout.is_empty());
        assert!(String::from_utf8(failed.stderr).unwrap().contains(message));
        assert_eq!(
            fs::read(reports.join("latest.json")).unwrap(),
            fallback.stdout
        );
        assert_eq!(fs::read_dir(&reports).unwrap().count(), 3);
    }
    assert_eq!(run(&["--format", "invalid"]).status.code(), Some(2));
    assert_eq!(run(&["--unknown"]).status.code(), Some(2));
    assert_eq!(run(&["--source-label"]).status.code(), Some(2));
    fs::remove_file(&meminfo).unwrap();
    assert_eq!(run(&[]).status.code(), Some(1));
    fs::remove_dir_all(&directory).unwrap();
}
