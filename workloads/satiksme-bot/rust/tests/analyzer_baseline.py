"""Build the retained analyzer oracle from Git without production test hooks."""
import os,re,subprocess
from pathlib import Path
ROOT=Path(__file__).resolve().parents[2]
from legacy_source import materialize_legacy
def build():
 BASELINE="1b740e79"
 legacy=materialize_legacy(ROOT/"rust/target/analyzer-oracle-source",BASELINE)
 # Build actual old functions with their original package-local access. Only the
 # package name/import location change; no production test exports are needed.
 prefix="workloads/satiksme-bot/internal/"
 base=legacy/"rust/target/analyzerbaseline";base.mkdir(parents=True,exist_ok=True)
 def baseline(path):return subprocess.check_output(["git","show",f"{BASELINE}:{prefix}{path}"],cwd=ROOT).decode()
 for name in subprocess.check_output(["git","ls-tree","-r","--name-only",BASELINE,"--",*[prefix+p for p in ("model","config","store","spacetime")]],cwd=ROOT.parents[1]).decode().splitlines():
  if not name.endswith((".go",".sql")) or name.endswith("_test.go"):continue
  destination=base/name.removeprefix(prefix);destination.parent.mkdir(parents=True,exist_ok=True);destination.write_text(baseline(name.removeprefix(prefix)).replace("satiksmebot/internal/","satiksmebot/rust/target/analyzerbaseline/"))
 for name in ("candidates.go","types.go","llm.go"):
  (base/name).write_text(baseline("chatanalyzer/"+name).replace("package chatanalyzer","package main",1).replace("satiksmebot/internal/","satiksmebot/rust/target/analyzerbaseline/"))
 function=re.search(r"func areaReportDescription\(.*?\n\}",baseline("chatanalyzer/service.go"),re.S)[0]
 (base/"description.go").write_text('package main\nimport "strings"\n'+function+'\n')
 (base/"probe.go").write_text((ROOT/"rust/tests/support/analyzer_probe.go.txt").read_text().replace("satiksmebot/internal/","satiksmebot/rust/target/analyzerbaseline/"))
 subprocess.run(["go","build","-o",str(ROOT/"rust/target/analyzer-go-baseline"),"./rust/target/analyzerbaseline"],cwd=legacy,check=True,env=dict(os.environ,GOARCH="amd64"))
 return ROOT/"rust/target/analyzer-go-baseline"
