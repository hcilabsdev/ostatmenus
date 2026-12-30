import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

val keystorePropsFile = rootProject.file("keystore.properties")
val keystoreProps = Properties().apply {
    if (keystorePropsFile.exists()) {
        keystorePropsFile.inputStream().use { load(it) }
    }
}

android {
    namespace = "org.ostatmenus"
    compileSdk = 36

    defaultConfig {
        applicationId = "org.ostatmenus"
        minSdk = 26
        targetSdk = 36
        versionCode = 7
        versionName = "0.3.2"

        ndk {
            abiFilters += listOf("arm64-v8a", "x86_64")
        }
    }

    packaging {
        jniLibs {
            useLegacyPackaging = false
        }
    }

    flavorDimensions += "edition"
    productFlavors {
        create("power") {
            dimension = "edition"
            buildConfigField("Boolean", "IS_POWER_EDITION", "true")
            buildConfigField("String", "EDITION_NAME", "\"Power\"")
        }
        create("store") {
            dimension = "edition"
            applicationIdSuffix = ".store"
            buildConfigField("Boolean", "IS_POWER_EDITION", "false")
            buildConfigField("String", "EDITION_NAME", "\"Store\"")
        }
    }

    signingConfigs {
        if (keystorePropsFile.exists()) {
            create("release") {
                storeFile = file(keystoreProps.getProperty("storeFile"))
                storePassword = keystoreProps.getProperty("storePassword")
                keyAlias = keystoreProps.getProperty("keyAlias")
                keyPassword = keystoreProps.getProperty("keyPassword")
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = if (keystorePropsFile.exists()) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
}

dependencies {
    val composeBom = platform("androidx.compose:compose-bom:2024.12.01")
    implementation(composeBom)
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.ui:ui-graphics")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.compose.material:material-icons-extended")

    // Power Edition only: non-root ADB-level escalation via Shizuku (excluded from Store flavor)
    add("powerImplementation", "dev.rikka.shizuku:api:13.1.5")
    add("powerImplementation", "dev.rikka.shizuku:provider:13.1.5")
}
