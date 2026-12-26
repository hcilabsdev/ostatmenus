package org.ostatmenus

import android.content.Context
import androidx.compose.runtime.mutableIntStateOf

enum class EscalationBackend(val label: String) {
    NONE("Sandbox"),
    ROOT("Root (su)"),
    SHIZUKU("Shizuku (ADB)"),
}

/** Store Edition: 100% Google Play compliant no-op bridge (no root or Shizuku SDK). */
object PowerPrivilegeBridge {
    val privilegeGen = mutableIntStateOf(0)
    fun registerListeners() {}
    fun unregisterListeners() {}
    fun isRootPresent(): Boolean = false
    fun isShizukuRunning(): Boolean = false
    fun isShizukuGranted(): Boolean = false
    fun activeBackend(): EscalationBackend = EscalationBackend.NONE
    fun requestEscalation(ctx: Context): Pair<Boolean, String> =
        false to "Privilege escalation is available in OpenStatMenus Power Edition."
    fun openShizukuPage(ctx: Context) {}
    fun execElevated(cmd: String): List<String>? = null
}
