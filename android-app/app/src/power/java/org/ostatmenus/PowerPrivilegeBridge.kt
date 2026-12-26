package org.ostatmenus

import android.content.Context
import android.content.Intent
import android.content.pm.PackageManager
import android.net.Uri
import android.os.Handler
import android.os.Looper
import androidx.compose.runtime.mutableIntStateOf
import rikka.shizuku.Shizuku
import java.io.File

enum class EscalationBackend(val label: String) {
    NONE("Sandbox"),
    ROOT("Root (su)"),
    SHIZUKU("Shizuku (ADB)"),
}

object PowerPrivilegeBridge {
    private const val SHIZUKU_REQ_CODE = 4207
    private val mainHandler = Handler(Looper.getMainLooper())

    /** Reactive counter bumped whenever Shizuku connects, disconnects, or grants permission. */
    val privilegeGen = mutableIntStateOf(0)

    @Volatile private var listenersRegistered = false

    private val binderReceivedListener = Shizuku.OnBinderReceivedListener {
        mainHandler.post { privilegeGen.intValue++ }
    }
    private val binderDeadListener = Shizuku.OnBinderDeadListener {
        mainHandler.post { privilegeGen.intValue++ }
    }
    private val permResultListener = Shizuku.OnRequestPermissionResultListener { requestCode, _ ->
        if (requestCode == SHIZUKU_REQ_CODE) {
            mainHandler.post { privilegeGen.intValue++ }
        }
    }

    fun registerListeners() {
        if (listenersRegistered) return
        listenersRegistered = true
        runCatching {
            Shizuku.addBinderReceivedListenerSticky(binderReceivedListener)
            Shizuku.addBinderDeadListener(binderDeadListener)
            Shizuku.addRequestPermissionResultListener(permResultListener)
        }
    }

    fun unregisterListeners() {
        if (!listenersRegistered) return
        listenersRegistered = false
        runCatching {
            Shizuku.removeBinderReceivedListener(binderReceivedListener)
            Shizuku.removeBinderDeadListener(binderDeadListener)
            Shizuku.removeRequestPermissionResultListener(permResultListener)
        }
    }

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
                false to "Approve the Shizuku dialog — OpenStatMenus will auto-refresh immediately."
            }.getOrElse {
                false to "Could not open Shizuku permission prompt: ${it.message}"
            }
        }
        val shizukuLaunch = runCatching {
            ctx.packageManager.getLaunchIntentForPackage("moe.shizuku.privileged.api")
        }.getOrNull()
        if (shizukuLaunch != null) {
            runCatching {
                shizukuLaunch.addFlags(Intent.FLAG_ACTIVITY_NEW_TASK)
                ctx.startActivity(shizukuLaunch)
            }
            return false to "Start Shizuku via Wireless Debugging, then return — auto-detects live."
        }
        return false to "Install & start Shizuku (Wireless Debugging, no root) or Root for kernel-wide lsof, /proc/net & all PIDs."
    }

    fun openShizukuPage(ctx: Context) {
        if (isShizukuRunning() && !isShizukuGranted()) {
            requestEscalation(ctx)
            return
        }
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
