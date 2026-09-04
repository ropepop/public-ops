package lv.jolkins.pixelorchestrator.app.ticket

internal object TicketStreamStartupRecoveryPolicy {
  fun waitingForFirstUsefulFrame(
    encoderActive: Boolean,
    encoderState: String,
    encoderStartAgeMillis: Long?,
    lastFrameAgeMillis: Long?,
    lastFrameSourceToServiceMillis: Long?,
    graceMillis: Long,
    sourceUsefulnessMillis: Long
  ): Boolean {
    if (
      encoderStartAgeMillis == null ||
      encoderStartAgeMillis < 0L ||
      graceMillis <= 0L ||
      encoderStartAgeMillis >= graceMillis
    ) {
      return false
    }
    if (!encoderActive && encoderState != "starting" && encoderState != "restarting") {
      return false
    }
    val usefulFrameFromCurrentEncoder =
      lastFrameAgeMillis != null &&
        lastFrameAgeMillis >= 0L &&
        lastFrameAgeMillis <= encoderStartAgeMillis &&
        lastFrameSourceToServiceMillis != null &&
        lastFrameSourceToServiceMillis <= sourceUsefulnessMillis
    return !usefulFrameFromCurrentEncoder
  }
}
