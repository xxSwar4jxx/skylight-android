import java.util.Properties

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

// Made on this computer by ../../build-apk.sh, and never leaves it.
val keys = Properties().apply {
    rootProject.file("signing/key.properties").takeIf { it.exists() }?.reader()?.use(::load)
}

android {
    namespace = "io.github.coppsary.skylight"
    compileSdk = 36

    defaultConfig {
        applicationId = "app.skylight.android"
        minSdk = 21
        targetSdk = 36
        versionCode = 1
        versionName = "0.1.0"
        val requestedAbis = (project.findProperty("skylight.abis") as String?)
            ?.split(",")
            ?.map(String::trim)
            ?.filter(String::isNotEmpty)
            ?: listOf("arm64-v8a", "armeabi-v7a", "x86_64", "x86")
        ndk { abiFilters += requestedAbis }
    }

    signingConfigs {
        if (keys.isNotEmpty()) create("local") {
            storeFile = rootProject.file("signing/skylight.jks")
            storePassword = keys.getProperty("password")
            keyAlias = "skylight"
            keyPassword = keys.getProperty("password")
        }
    }

    buildTypes {
        release { signingConfig = signingConfigs.findByName("local") }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    // Smaller to pass on; the phone unpacks it when it installs the app.
    packaging { jniLibs { useLegacyPackaging = true } }
    lint { checkReleaseBuilds = false }
}

kotlin { compilerOptions { jvmTarget.set(org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_17) } }
