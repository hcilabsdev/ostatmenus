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
    @JvmStatic external fun nativeInspectJson(): String
    @JvmStatic external fun nativeStorageBreakdownJson(): String
    @JvmStatic external fun nativeSpaceMapJson(rootPath: String): String
    @JvmStatic external fun nativeNetAnalyzerJson(action: String, arg1: String, arg2: String, arg3: String): String
    @JvmStatic external fun nativeEditionJson(): String

    fun safeInit(dbPath: String) {
        if (loaded) {
            try { nativeInit(dbPath) } catch (_: Throwable) {}
        }
    }

    fun safeSampleJson(): String? {
        if (!loaded) return null
        return try { nativeSampleJson() } catch (_: Throwable) { null }
    }

    fun safeInspectJson(): String? {
        if (!loaded) return null
        return try { nativeInspectJson() } catch (_: Throwable) { null }
    }

    fun safeStorageBreakdownJson(): String? {
        if (!loaded) return null
        return try { nativeStorageBreakdownJson() } catch (_: Throwable) { null }
    }

    fun safeSpaceMapJson(rootPath: String = ""): String? {
        if (!loaded) return null
        return try { nativeSpaceMapJson(rootPath) } catch (_: Throwable) { null }
    }

    fun safeNetAnalyzerJson(action: String, arg1: String = "", arg2: String = "", arg3: String = ""): String? {
        if (!loaded) return null
        return try { nativeNetAnalyzerJson(action, arg1, arg2, arg3) } catch (_: Throwable) { null }
    }
}
