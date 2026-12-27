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
    @JvmStatic external fun nativeTriageJson(): String
    @JvmStatic external fun nativeDiskBenchJson(targetPath: String, mode: String, sizeMb: Int, blockKb: Int, directIo: Boolean): String
    @JvmStatic external fun nativeDiskBenchProgressJson(): String
    @JvmStatic external fun nativeDiskBenchCancel()
    @JvmStatic external fun nativeSysBenchJson(): String
    @JvmStatic external fun nativeSysBenchProgressJson(): String
    @JvmStatic external fun nativeSysBenchCancel()
    @JvmStatic external fun nativeEditionJson(): String
    @JvmStatic external fun nativeI18nJson(langCode: String): String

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

    fun safeTriageJson(): String? {
        if (!loaded) return null
        return try { nativeTriageJson() } catch (_: Throwable) { null }
    }

    fun safeDiskBenchJson(
        targetPath: String = "",
        mode: String = "sequential",
        sizeMb: Int = 128,
        blockKb: Int = 1024,
        directIo: Boolean = true,
    ): String? {
        if (!loaded) return null
        return try { nativeDiskBenchJson(targetPath, mode, sizeMb, blockKb, directIo) } catch (_: Throwable) { null }
    }

    fun safeDiskBenchProgressJson(): String? {
        if (!loaded) return null
        return try { nativeDiskBenchProgressJson() } catch (_: Throwable) { null }
    }

    fun safeDiskBenchCancel() {
        if (loaded) {
            try { nativeDiskBenchCancel() } catch (_: Throwable) {}
        }
    }

    fun safeSysBenchJson(): String? {
        if (!loaded) return null
        return try { nativeSysBenchJson() } catch (_: Throwable) { null }
    }

    fun safeSysBenchProgressJson(): String? {
        if (!loaded) return null
        return try { nativeSysBenchProgressJson() } catch (_: Throwable) { null }
    }

    fun safeSysBenchCancel() {
        if (loaded) {
            try { nativeSysBenchCancel() } catch (_: Throwable) {}
        }
    }

    fun safeI18nJson(langCode: String = "auto"): String? {
        if (!loaded) return null
        return try { nativeI18nJson(langCode) } catch (_: Throwable) { null }
    }
}
