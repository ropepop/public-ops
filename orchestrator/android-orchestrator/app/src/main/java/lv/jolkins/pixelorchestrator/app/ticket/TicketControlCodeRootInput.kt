package lv.jolkins.pixelorchestrator.app.ticket

internal object TicketControlCodeRootInput {
  const val LEASE_DIRECTORY = "/data/local/pixel-stack/run"
  const val LEASE_PREFIX = "ticket-control-code-ime-lease-"
  const val HELPER_ASSET = "ticket-root-keyboard"
  const val HELPER_PATH = "/data/local/pixel-stack/bin/pixel-ticket-root-keyboard"
  private const val IME_RESTORE_WATCHDOG_SECONDS = "5"
  private val digitsPattern = Regex("^[0-9]{2,8}${'$'}")

  fun buildTypeScript(
    digits: String,
    inputX: Int,
    inputY: Int,
    openX: Int? = null,
    openY: Int? = null
  ): String {
    require(digitsPattern.matches(digits)) { "control code must contain 2 to 8 digits" }
    require(inputX >= 0 && inputY >= 0) {
      "control-code coordinates must be non-negative"
    }
    require((openX == null) == (openY == null)) {
      "control-code open coordinates must be provided together"
    }
    if (openX != null && openY != null) {
      require(openX >= 0 && openY >= 0) {
        "control-code open coordinates must be non-negative"
      }
    }
    val openArguments = if (openX != null && openY != null) {
      "--open-x $openX --open-y $openY "
    } else {
      ""
    }
    return """
      set -o pipefail
      ticket_ime_lease_dir=$LEASE_DIRECTORY
      ticket_ime_lease=""
      ticket_ime_watchdog_pid=""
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
          ticket_restore_ime_lease "${'$'}ticket_stale_lease" || true
        done
      }
      ticket_hardware_keyboard_pref="${'$'}(settings get secure show_ime_with_hard_keyboard 2>/dev/null)"
      ticket_hardware_keyboard_pref_changed=0
      ticket_restore_hardware_keyboard_pref() {
        [ "${'$'}ticket_hardware_keyboard_pref_changed" -eq 1 ] || return 0
        case "${'$'}ticket_hardware_keyboard_pref" in
          ''|null) settings delete secure show_ime_with_hard_keyboard >/dev/null 2>&1 ;;
          *) settings put secure show_ime_with_hard_keyboard "${'$'}ticket_hardware_keyboard_pref" >/dev/null 2>&1 ;;
        esac
      }
      ticket_restore_type_state() {
        ticket_restore_hardware_keyboard_pref
        [ -n "${'$'}ticket_ime_lease" ] && ticket_restore_ime_lease "${'$'}ticket_ime_lease" || true
      }
      trap 'ticket_restore_type_state' EXIT
      trap 'ticket_restore_type_state; trap - EXIT HUP INT TERM; exit 143' HUP INT TERM
      if [ "${'$'}ticket_hardware_keyboard_pref" != "0" ]; then
        ticket_hardware_keyboard_pref_changed=1
        settings put secure show_ime_with_hard_keyboard 0 >/dev/null 2>&1 || exit 43
      fi
      [ -x $HELPER_PATH ] || exit 52
      mkdir -p "${'$'}ticket_ime_lease_dir" || exit 55
      ticket_restore_stale_ime_leases
      ticket_ime_id="${'$'}(settings get secure default_input_method 2>/dev/null)"
      case "${'$'}ticket_ime_id" in
        */*) ;;
        *) ticket_ime_id="${'$'}(ime list -s 2>/dev/null | head -n 1)" ;;
      esac
      case "${'$'}ticket_ime_id" in */*) ;; *) exit 56 ;; esac
      ticket_ime_lease="${'$'}ticket_ime_lease_dir/$LEASE_PREFIX${'$'}${'$'}-${'$'}(date +%s%N)"
      umask 077
      printf '%s\n' "${'$'}ticket_ime_id" > "${'$'}ticket_ime_lease" || exit 57
      setsid sh -c '
        sleep $IME_RESTORE_WATCHDOG_SECONDS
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
      ime disable "${'$'}ticket_ime_id" >/dev/null 2>&1 || exit 58
      printf '%s\n' '$digits' | $HELPER_PATH ${openArguments}--input-x $inputX --input-y $inputY >/dev/null 2>&1
      ticket_root_keyboard_rc=${'$'}?
      if [ "${'$'}ticket_root_keyboard_rc" -ne 0 ]; then
        kill "${'$'}ticket_ime_watchdog_pid" >/dev/null 2>&1 || true
        wait "${'$'}ticket_ime_watchdog_pid" >/dev/null 2>&1 || true
        exit "${'$'}ticket_root_keyboard_rc"
      fi
      ticket_ime_lease=""
      ticket_restore_hardware_keyboard_pref
      ticket_hardware_keyboard_pref_changed=0
      trap - EXIT HUP INT TERM
      exit 0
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
