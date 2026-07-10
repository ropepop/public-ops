package lv.jolkins.pixelorchestrator.app.ticket

internal object TicketControlCodeRootInput {
  const val LEASE_DIRECTORY = "/data/local/pixel-stack/run"
  const val LEASE_PREFIX = "ticket-control-code-ime-lease-"
  private const val FOCUS_SETTLE_SECONDS = "0.300"
  private const val VALUE_SETTLE_SECONDS = "0.080"
  private const val RESTORE_SETTLE_SECONDS = "0.040"
  private const val WATCHDOG_SECONDS = "2"
  private const val KEY_DELAY_MILLIS = 4
  private const val CLEAR_KEY_COUNT = 8
  private val digitsPattern = Regex("^[0-9]{2,8}${'$'}")

  fun buildTypeSubmitScript(
    digits: String,
    inputX: Int,
    inputY: Int,
    submitX: Int,
    submitY: Int
  ): String {
    require(digitsPattern.matches(digits)) { "control code must contain 2 to 8 digits" }
    require(inputX >= 0 && inputY >= 0 && submitX >= 0 && submitY >= 0) {
      "control-code coordinates must be non-negative"
    }
    val clearKeys = List(CLEAR_KEY_COUNT) { "KEYCODE_DEL" }.joinToString(" ")
    return """
      ticket_ime_lease_dir=$LEASE_DIRECTORY
      ticket_restore_ime_lease() {
        ticket_restore_lease="${'$'}1"
        ticket_restore_id="${'$'}(head -n 1 "${'$'}ticket_restore_lease" 2>/dev/null)"
        case "${'$'}ticket_restore_id" in
          */*)
            if ime enable "${'$'}ticket_restore_id" >/dev/null 2>&1 &&
              ime set "${'$'}ticket_restore_id" >/dev/null 2>&1; then
              rm -f "${'$'}ticket_restore_lease" >/dev/null 2>&1 || true
              return 0
            fi
            ;;
        esac
        return 1
      }
      ticket_restore_stale_ime_leases() {
        for ticket_stale_lease in "${'$'}ticket_ime_lease_dir"/$LEASE_PREFIX*; do
          [ -f "${'$'}ticket_stale_lease" ] || continue
          ticket_restore_ime_lease "${'$'}ticket_stale_lease"
        done
      }
      mkdir -p "${'$'}ticket_ime_lease_dir" || exit 40
      ticket_restore_stale_ime_leases
      ticket_ime_id="${'$'}(settings get secure default_input_method 2>/dev/null)"
      case "${'$'}ticket_ime_id" in
        */*) ;;
        *) ticket_ime_id="${'$'}(ime list -s 2>/dev/null | head -n 1)" ;;
      esac
      case "${'$'}ticket_ime_id" in */*) ;; *) exit 41 ;; esac
      ticket_ime_lease="${'$'}ticket_ime_lease_dir/$LEASE_PREFIX${'$'}${'$'}-${'$'}(date +%s%N)"
      umask 022
      printf '%s\n' "${'$'}ticket_ime_id" > "${'$'}ticket_ime_lease" || exit 42
      trap 'ticket_restore_ime_lease "${'$'}ticket_ime_lease"' EXIT
      trap 'ticket_restore_ime_lease "${'$'}ticket_ime_lease"; trap - EXIT HUP INT TERM; exit 143' HUP INT TERM
      setsid sh -c '
        sleep $WATCHDOG_SECONDS
        ticket_watchdog_lease="${'$'}1"
        ticket_watchdog_id="${'$'}(head -n 1 "${'$'}ticket_watchdog_lease" 2>/dev/null)"
        case "${'$'}ticket_watchdog_id" in
          */*)
            if ime enable "${'$'}ticket_watchdog_id" >/dev/null 2>&1 &&
              ime set "${'$'}ticket_watchdog_id" >/dev/null 2>&1; then
              rm -f "${'$'}ticket_watchdog_lease" >/dev/null 2>&1 || true
            fi
            ;;
        esac
      ' ticket-control-code-ime-watchdog "${'$'}ticket_ime_lease" </dev/null >/dev/null 2>&1 &
      ticket_ime_watchdog_pid=${'$'}!
      ime disable "${'$'}ticket_ime_id" >/dev/null 2>&1 || exit 43
      input tap $inputX $inputY >/dev/null 2>&1 || exit 44
      sleep $FOCUS_SETTLE_SECONDS
      input keyevent KEYCODE_MOVE_END >/dev/null 2>&1 || exit 45
      input keyevent --delay $KEY_DELAY_MILLIS $clearKeys >/dev/null 2>&1 || exit 46
      input text '$digits' >/dev/null 2>&1 || exit 47
      sleep $VALUE_SETTLE_SECONDS
      input keyevent KEYCODE_TAB >/dev/null 2>&1 || exit 48
      ticket_restore_ime_lease "${'$'}ticket_ime_lease" || exit 49
      trap - EXIT HUP INT TERM
      sleep $RESTORE_SETTLE_SECONDS
      input tap $submitX $submitY >/dev/null 2>&1
      ticket_submit_rc=${'$'}?
      kill "${'$'}ticket_ime_watchdog_pid" >/dev/null 2>&1 || true
      exit "${'$'}ticket_submit_rc"
    """.trimIndent()
  }

  fun buildRestoreStaleImeLeasesScript(): String = """
    ticket_ime_lease_dir=$LEASE_DIRECTORY
    for ticket_ime_lease in "${'$'}ticket_ime_lease_dir"/$LEASE_PREFIX*; do
      [ -f "${'$'}ticket_ime_lease" ] || continue
      ticket_ime_id="${'$'}(head -n 1 "${'$'}ticket_ime_lease" 2>/dev/null)"
      case "${'$'}ticket_ime_id" in
        */*)
          if ime enable "${'$'}ticket_ime_id" >/dev/null 2>&1 &&
            ime set "${'$'}ticket_ime_id" >/dev/null 2>&1; then
            rm -f "${'$'}ticket_ime_lease" >/dev/null 2>&1 || true
          fi
          ;;
      esac
    done
    ticket_current_ime="${'$'}(settings get secure default_input_method 2>/dev/null)"
    case "${'$'}ticket_current_ime" in
      */*) ;;
      *)
        ticket_fallback_ime="${'$'}(ime list -s 2>/dev/null | head -n 1)"
        case "${'$'}ticket_fallback_ime" in
          */*)
            ime enable "${'$'}ticket_fallback_ime" >/dev/null 2>&1 || true
            ime set "${'$'}ticket_fallback_ime" >/dev/null 2>&1 || true
            ;;
        esac
        ;;
    esac
  """.trimIndent()
}
