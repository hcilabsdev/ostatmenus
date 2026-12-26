package org.ostatmenus

object OStatBridge {
    private var loaded = false

    init {
        try {
            System.loadLibrary("ostat_mobile")
            loaded = true
        } catch (_: UnsatisfiedLinkError) {
            loaded = false
        }
    }

    val isNativeLoaded: Boolean get() = loaded

    @JvmStatic external fun nativeInit(dbPath: String): Boolean
    @JvmStatic external fun nativeSampleJson(): String
    @JvmStatic external fun nativeHistoryJson(metric: String, range: String, buckets: Int): String

    fun safeInit(dbPath: String) {
        if (loaded) {
            try { nativeInit(dbPath) } catch (_: Throwable) {}
        }
    }

    fun safeSampleJson(): String? {
        if (!loaded) return null
        return try { nativeSampleJson() } catch (_: Throwable) { null }
    }
}
