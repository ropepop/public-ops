package lv.jolkins.pixelorchestrator.app.ticket

internal object TicketControlCodeRootInput {
  const val LEASE_DIRECTORY = "/data/local/pixel-stack/run"
  const val LEASE_PREFIX = "ticket-control-code-ime-lease-"
  const val HELPER_ASSET = "ticket-root-keyboard"
  const val HELPER_PATH = "/data/local/pixel-stack/bin/pixel-ticket-root-keyboard"
  private val digitsPattern = Regex("^[0-9]{2,8}${'$'}")

  fun buildTypeScript(
    digits: String,
    inputX: Int,
    inputY: Int
  ): String {
    require(digitsPattern.matches(digits)) { "control code must contain 2 to 8 digits" }
    require(inputX >= 0 && inputY >= 0) {
      "control-code coordinates must be non-negative"
    }
    return """
      set -o pipefail
      ticket_hardware_keyboard_pref="${'$'}(settings get secure show_ime_with_hard_keyboard 2>/dev/null)"
      ticket_hardware_keyboard_pref_changed=0
      ticket_restore_hardware_keyboard_pref() {
        [ "${'$'}ticket_hardware_keyboard_pref_changed" -eq 1 ] || return 0
        case "${'$'}ticket_hardware_keyboard_pref" in
          ''|null) settings delete secure show_ime_with_hard_keyboard >/dev/null 2>&1 ;;
          *) settings put secure show_ime_with_hard_keyboard "${'$'}ticket_hardware_keyboard_pref" >/dev/null 2>&1 ;;
        esac
      }
      trap 'ticket_restore_hardware_keyboard_pref' EXIT
      trap 'ticket_restore_hardware_keyboard_pref; trap - EXIT HUP INT TERM; exit 143' HUP INT TERM
      if [ "${'$'}ticket_hardware_keyboard_pref" != "0" ]; then
        ticket_hardware_keyboard_pref_changed=1
        settings put secure show_ime_with_hard_keyboard 0 >/dev/null 2>&1 || exit 43
      fi
      [ -x $HELPER_PATH ] || exit 52
      printf '%s\n' '$digits' | $HELPER_PATH --input-x $inputX --input-y $inputY >/dev/null 2>&1
      ticket_root_keyboard_rc=${'$'}?
      ticket_restore_hardware_keyboard_pref
      ticket_hardware_keyboard_pref_changed=0
      trap - EXIT HUP INT TERM
      exit "${'$'}ticket_root_keyboard_rc"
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
