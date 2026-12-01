#!/usr/bin/env python3
"""Check fact selection locally. Pass --live to measure its effect on each ruling."""

import json
from pathlib import Path
import time

import server
from test_smoke import design_cases, live_requested, request, running_server


def variants(case):
    for excluded in [None, *range(len(case["facts"]))]:
        facts = [fact for index, fact in enumerate(case["facts"]) if index != excluded]
        yield excluded, dict(case, facts=facts)


def audit():
    results = []
    with running_server() as url:
        for title, case in design_cases():
            trials = []
            for excluded, trial in variants(case):
                while True:
                    status, result = request(url, "/api/deliberate", {"model": "d3", "case": trial})
                    if status != 429:
                        break
                    time.sleep(result["error"].get("retry_after", 3))
                assert status == 200, f"{title}: HTTP {status}: {result}"
                trials.append({"excluded": None if excluded is None else case["facts"][excluded], "ruling": result})
            baseline = trials[0]["ruling"]["verdict"]
            leader = baseline["choice"]
            shifts = [(trial["ruling"]["verdict"]["probabilities"][leader] - baseline["probabilities"][leader]) * 100
                      for trial in trials[1:]]
            moved = max(abs(shift) for shift in shifts)
            results.append({"title": title, "case": case, "baseline_leader": leader,
                            "leader_shifts_pp": shifts, "max_leader_shift_pp": moved, "trials": trials})
            print(f"{'PASS' if moved >= 10 else 'FAIL'} {title}: leader={leader}, excluded-fact shifts="
                  + ", ".join(f"{shift:+.1f}" for shift in shifts) + " pp", flush=True)
    path = Path(__file__).resolve().parent / "verification" / "case-facts.json"
    path.parent.mkdir(exist_ok=True)
    path.write_text(json.dumps({"model": "d3", "method": "All three admitted, then each excluded independently once",
                                "results": results}, ensure_ascii=False, indent=2) + "\n")
    assert all(result["max_leader_shift_pp"] >= 10 for result in results), "A case needs stronger facts; inspect case-facts.json"
    print(f"PASS all {len(results)} new cases: each trio moves its original leader by at least 10 percentage points", flush=True)


if __name__ == "__main__":
    if live_requested(__doc__):
        audit()
    else:
        for _, case in design_cases():
            for excluded, trial in variants(case):
                model, clean = server.validate({"model": "d3", "case": trial})
                prompt = server.make_request(model, clean)["state"].splitlines()
                for index, fact in enumerate(case["facts"]):
                    assert (f"- {fact}" in prompt) == (index != excluded)
        print("PASS offline fact selection")
