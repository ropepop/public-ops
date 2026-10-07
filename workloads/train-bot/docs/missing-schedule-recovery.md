# Missing schedule recovery

1. Inspect the GTFS fetch and snapshot validation failure.
2. Re-run `make scrape` in a local diagnostic workspace and inspect its output.
   Live schedule publication belongs to the existing runtime owner; do not
   start a parallel synchronization process.
3. Keep serving the last valid snapshot while the official feed is unavailable.
   PDF timetables are not merged into this runtime and are not an automatic
   recovery source.
4. Confirm the stale-data banner is visible and freshness-sensitive alerts stay
   paused until a valid same-day snapshot is committed.
5. Verify stored service-day data, readiness and the served station/departure
   journey after recovery; see [daily freshness](daily-freshness-check.md).
