package lv.jolkins.pixelorchestrator.coreconfig

object StackPaths {
  const val BASE = "/data/local/pixel-stack"
  const val BIN = "$BASE/bin"
  const val CONF = "$BASE/conf"
  const val RUN = "$BASE/run"
  const val LOG = "$BASE/logs"
  const val SSH = "$BASE/ssh"
  const val VPN = "$BASE/vpn"
  const val APPS = "$BASE/apps"
  const val BACKUPS = "$BASE/backups"
  const val ACTION_RESULTS = "$RUN/orchestrator-action-results"

  const val CONFIG_JSON = "$CONF/orchestrator-config-v1.json"
  const val STATE_JSON = "$RUN/orchestrator-state-v1.json"
}
