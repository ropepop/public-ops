package lv.jolkins.pixelorchestrator.app

import android.content.BroadcastReceiver
import android.content.Context
import android.content.Intent
import android.os.Build
import android.os.Process
import android.util.Log
import lv.jolkins.pixelorchestrator.app.ticket.TicketStreamService

internal fun ticketAdoptionSenderVerified(sdk: Int, uid: Int, flags: Int): Boolean =
  sdk >= 34 && (uid == Process.ROOT_UID || uid == Process.SHELL_UID ||
    // Android 16 strips this hidden flag from every sender except the device shell before delivery.
    (sdk == 36 && uid == Process.INVALID_UID && (flags and 0x00400000) != 0))

class OrchestratorActionReceiver : BroadcastReceiver() {
  override fun onReceive(context: Context, intent: Intent?) {
    val action = OrchestratorShellCommand.normalizeAction(intent?.getStringExtra(OrchestratorShellCommand.EXTRA_ACTION))
    if (action == "ticket_adopt_current") {
      if (!ticketAdoptionSenderVerified(Build.VERSION.SDK_INT, senderUidForLog(), intent?.flags ?: 0)) {
        Log.w(TAG, "command_rejected reason=adoption_sender_unverified")
        return
      }
      val runId = intent?.getStringExtra(OrchestratorShellCommand.EXTRA_PIXEL_RUN_ID)?.trim().orEmpty()
      if (!runId.matches(Regex("[A-Za-z0-9._:-]{1,96}"))) {
        Log.w(TAG, "command_rejected reason=adoption_run_id_invalid")
        return
      }
      if (!TicketStreamService.adoptCurrentIfRunning(runId)) {
        Log.w(TAG, "command_rejected reason=adoption_owner_inactive")
      }
      return
    }
    if (!isTrustedSender()) {
      Log.w(TAG, "command_rejected reason=untrusted_sender uid=${senderUidForLog()}")
      return
    }
    val component = intent?.getStringExtra(OrchestratorShellCommand.EXTRA_COMPONENT)?.trim().orEmpty()
    val pixelRunId = intent?.getStringExtra(OrchestratorShellCommand.EXTRA_PIXEL_RUN_ID)?.trim().orEmpty()
    val dryRun = intent?.getBooleanExtra(OrchestratorShellCommand.EXTRA_DRY_RUN, false) ?: false
    val fastTicketRedeploy =
      intent?.getBooleanExtra(OrchestratorShellCommand.EXTRA_FAST_TICKET_REDEPLOY, false) ?: false
    if (action.isBlank()) {
      Log.w(TAG, "command_rejected reason=missing_action component=$component run_id=$pixelRunId")
      return
    }

    val supervisorAction = OrchestratorShellCommand.toSupervisorAction(action)
    if (supervisorAction == null) {
      Log.w(TAG, "command_rejected action=$action component=$component run_id=$pixelRunId reason=unknown_action")
      return
    }
    Log.i(TAG, "command_accepted action=$action component=$component run_id=$pixelRunId")
    SupervisorService.start(
      context = context,
      action = supervisorAction,
      component = component,
      pixelRunId = pixelRunId,
      commandAction = action,
      dryRun = dryRun,
      fastTicketRedeploy = fastTicketRedeploy,
      cleanupTrigger = CleanupTrigger.MANUAL.wireValue()
    )
  }

  companion object {
    private const val TAG = "OrchestratorActionReceiver"

    private fun OrchestratorActionReceiver.isTrustedSender(): Boolean {
      if (Build.VERSION.SDK_INT < Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
        return true
      }
      return senderUidForLog() in setOf(
        Process.ROOT_UID,
        Process.SHELL_UID,
        Process.SYSTEM_UID,
        Process.myUid()
      )
    }

    private fun OrchestratorActionReceiver.senderUidForLog(): Int {
      return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
        sentFromUid
      } else {
        -1
      }
    }
  }
}
