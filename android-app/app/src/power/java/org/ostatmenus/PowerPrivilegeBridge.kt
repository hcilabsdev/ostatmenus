package org.ostatmenus

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import rikka.shizuku.Shizuku
import java.io.File

enum class EscalationBackend(val label: String) {
    NONE("Sandbox"),
    ROOT("Root (su)"),
    SHIZUKU("Shizuku (ADB)"),
}

object PowerPrivilegeBridge {
    private const val SHIZUKU_REQ_CODE = 4207

    private val rootBinaryPresent: Boolean by lazy {
        listOf("/system/xbin/su", "/system/bin/su", "/sbin/su", "/su/bin/su", "/data/local/su")
            .any { runCatching { File(it).exists() }.getOrDefault(false) }
    }

    fun isRootPresent(): Boolean = rootBinaryPresent

    fun isShizukuRunning(): Boolean = runCatching { Shizuku.pingBinder() }.getOrDefault(false)

    fun isShizukuGranted(): Boolean = runCatching {
        Shizuku.pingBinder() &&
            !Shizuku.isPreV11() &&
            Shizuku.checkSelfPermission() == PackageManager.PERMISSION_GRANTED
    }.getOrDefault(false)

    fun activeBackend(): EscalationBackend = when {
        rootBinaryPresent -> EscalationBackend.ROOT
        isShizukuGranted() -> EscalationBackend.SHIZUKU
        else -> EscalationBackend.NONE
    }

    /**
     * Attempts to elevate interactively:
     * - If rooted (`su`), returns ready immediately.
     * - If Shizuku binder is running, requests Shizuku permission via native Android dialog.
     * - Otherwise opens Shizuku app if installed, or returns a clear guidance message.
     */
    fun requestEscalation(ctx: Context): Pair<Boolean, String> {
        if (rootBinaryPresent) {
            return true to "Root (su) ready — running kernel-wide scan."
        }
        if (isShizukuRunning()) {
            if (isShizukuGranted()) {
                return true to "Shizuku (ADB shell) granted — running elevated scan."
            }
            return runCatching {
                Shizuku.requestPermission(SHIZUKU_REQ_CODE)
                false to "Approve the Shizuku prompt, then tap Escalate again."
            }.getOrElse {
                false to "Could not open Shizuku permission prompt: ${it.message}"
            }
        }
        // Check if Shizuku app is installed (not yet started)
        val shizukuLaunch = runCatching {
            ctx.packageManager.getLaunchIntentForPackage("moe.shizuku.privileged.api")
        }.getOrNull()
        if (shizukuLaunch != null) {
            runCatching {
                shizukuLaunch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                ctx.startActivity(shizukuLaunch)
            }
            return false to "Start Shizuku via Wireless Debugging, then return & tap Escalate."
        }
        return false to "Needs Root (su) or Shizuku (non-root Wireless Debugging) for kernel-wide lsof & /proc/net."
    }

    fun openShizukuPage(ctx: Context) {
        runCatching {
            val launch = ctx.packageManager.getLaunchIntentForPackage("moe.shizuku.privileged.api")
            if (launch != null) {
                launch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                ctx.startActivity(launch)
            } else {
                val url = Intent(Intent.ACTION_VIEW, Uri.parse("https://shizuku.rikka.app/"))
                    .addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                ctx.startActivity(url)
            }
        }
    }

    /**
     * Executes a shell command under Root (`su`) or authorized Shizuku (ADB shell `uid=2000`).
     * Returns stdout lines or null if no elevated backend is active.
     */
    fun execElevated(cmd: String): List<String>? {
        if (rootBinaryPresent) {
            return runCatching {
                val p = Runtime.getRuntime().exec(arrayOf("su", "-c", cmd))
                val out = p.inputStream.bufferedReader().readLines()
                p.waitFor()
                out
            }.getOrNull()
        }
        if (isShizukuGranted()) {
            return runCatching {
                val m = Shizuku::class.java.getDeclaredMethod(
                    "newProcess",
                    Array<String>::class.java,
                    Array<String>::class.java,
                    String::class.java
                )
                m.isAccessible = true
                val proc = m.invoke(null, arrayOf("sh", "-c", cmd), null, null) as Process
                val out = proc.inputStream.bufferedReader().readLines()
                proc.waitFor()
                out
            }.getOrNull()
        }
        return null
    }
}
