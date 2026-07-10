package lv.jolkins.pixelorchestrator.app.ticket

internal object TicketControlCodeRootInput {
  const val LEASE_DIRECTORY = "/data/local/pixel-stack/run"
  const val LEASE_PREFIX = "ticket-control-code-ime-lease-"
  const val HELPER_ASSET = "ticket-root-keyboard"
  const val HELPER_PATH = "/data/local/pixel-stack/bin/pixel-ticket-root-keyboard"
  private const val RESTORE_AFTER_SECONDS = 5
  private val digitsPattern = Regex("^[0-9]{2,8}${'$'}")

  fun buildTypeScript(
    digits: String,
    inputX: Int,
    inputY: Int,
    openX: Int? = null,
    openY: Int? = null
  ): String {
    require(digitsPattern.matches(digits)) { "control code must contain 2 to 8 digits" }
    require(inputX >= 0 && inputY >= 0) { "control-code coordinates must be non-negative" }
    require((openX == null) == (openY == null)) { "control-code open coordinates must be provided together" }
    require(openX == null || openX >= 0 && openY!! >= 0) { "control-code open coordinates must be non-negative" }
    val open = if (openX == null) "" else "--open-x $openX --open-y $openY "
    return """
      ticket_ime="${'$'}(settings get secure default_input_method 2>/dev/null)"
      case "${'$'}ticket_ime" in */*) ;; *) ticket_ime="${'$'}(ime list -s 2>/dev/null | head -n 1)" ;; esac
      case "${'$'}ticket_ime" in */*) ;; *) exit 56 ;; esac
      ticket_lease=""
      ticket_restore() {
        ticket_restore_file="${'$'}1"
        ticket_restore_ime="${'$'}(sed -n '1p' "${'$'}ticket_restore_file" 2>/dev/null)"
        ticket_restore_pref="${'$'}(sed -n '2p' "${'$'}ticket_restore_file" 2>/dev/null)"
        case "${'$'}ticket_restore_ime" in */*) ;; *) return 1 ;; esac
        ime enable "${'$'}ticket_restore_ime" >/dev/null 2>&1 &&
          ime set "${'$'}ticket_restore_ime" >/dev/null 2>&1 || return 1
        case "${'$'}ticket_restore_pref" in
          ''|__delete__) settings delete secure show_ime_with_hard_keyboard >/dev/null 2>&1 || return 1 ;;
          *) settings put secure show_ime_with_hard_keyboard "${'$'}ticket_restore_pref" >/dev/null 2>&1 || return 1 ;;
        esac
        rm -f "${'$'}ticket_restore_file"
      }
      ticket_finish() {
        [ -z "${'$'}ticket_lease" ] || ticket_restore "${'$'}ticket_lease" || true
      }
      [ -x $HELPER_PATH ] || exit 52
      mkdir -p $LEASE_DIRECTORY || exit 55
      ticket_pref="${'$'}(settings get secure show_ime_with_hard_keyboard 2>/dev/null)"
      case "${'$'}ticket_pref" in ''|null) ticket_pref=__delete__ ;; esac
      ticket_lease=$LEASE_DIRECTORY/$LEASE_PREFIX${'$'}${'$'}-${'$'}(date +%s%N)
      umask 077
      printf '%s\n%s\n' "${'$'}ticket_ime" "${'$'}ticket_pref" > "${'$'}ticket_lease" || exit 57
      setsid sh -c '
        sleep $RESTORE_AFTER_SECONDS
        f="${'$'}1"; attempts=0
        while [ "${'$'}attempts" -lt 3 ] && [ -f "${'$'}f" ]; do
          i="${'$'}(sed -n "1p" "${'$'}f" 2>/dev/null)"; p="${'$'}(sed -n "2p" "${'$'}f" 2>/dev/null)"
          if ime enable "${'$'}i" >/dev/null 2>&1 && ime set "${'$'}i" >/dev/null 2>&1; then
            case "${'$'}p" in
              ''|__delete__) settings delete secure show_ime_with_hard_keyboard >/dev/null 2>&1 && rm -f "${'$'}f" && exit 0 ;;
              *) settings put secure show_ime_with_hard_keyboard "${'$'}p" >/dev/null 2>&1 && rm -f "${'$'}f" && exit 0 ;;
            esac
          fi
          attempts=${'$'}((attempts + 1))
          sleep 0.25
        done
      ' ticket-ime-watchdog "${'$'}ticket_lease" </dev/null >/dev/null 2>&1 &
      trap 'ticket_finish' EXIT
      trap 'ticket_finish; trap - EXIT HUP INT TERM; exit 143' HUP INT TERM
      settings put secure show_ime_with_hard_keyboard 0 >/dev/null 2>&1 || exit 43
      ime disable "${'$'}ticket_ime" >/dev/null 2>&1 || exit 58
      printf '%s\n' '$digits' | $HELPER_PATH ${open}--input-x $inputX --input-y $inputY >/dev/null 2>&1
      ticket_rc=${'$'}?
      [ "${'$'}ticket_rc" -eq 0 ] || exit "${'$'}ticket_rc"
      ticket_lease=""
      trap - EXIT HUP INT TERM
      exit 0
    """.trimIndent()
  }

  fun buildRestoreStaleImeLeasesScript(): String = """
    for ticket_lease in "$LEASE_DIRECTORY"/$LEASE_PREFIX*; do
      [ -f "${'$'}ticket_lease" ] || continue
      ticket_ime="${'$'}(head -n 1 "${'$'}ticket_lease" 2>/dev/null)"
      ticket_pref="${'$'}(sed -n '2p' "${'$'}ticket_lease" 2>/dev/null)"
      case "${'$'}ticket_ime" in
        */*)
          ime enable "${'$'}ticket_ime" >/dev/null 2>&1 && ime set "${'$'}ticket_ime" >/dev/null 2>&1 || continue
          case "${'$'}ticket_pref" in
            ''|__delete__) settings delete secure show_ime_with_hard_keyboard >/dev/null 2>&1 || continue ;;
            *) settings put secure show_ime_with_hard_keyboard "${'$'}ticket_pref" >/dev/null 2>&1 || continue ;;
          esac
          ;;
        *) continue ;;
      esac
      rm -f "${'$'}ticket_lease"
    done
  """.trimIndent()
}
