import java.util.Properties

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
}

// Signing: release keystore comes from env (CI) or ~/.gradle/cendekia-keystore.properties (local).
val keystoreProps = Properties().apply {
    val f = rootProject.file("keystore.properties")
    if (f.exists()) f.inputStream().use { load(it) }
}
fun secret(name: String): String? =
    (System.getenv(name) ?: keystoreProps.getProperty(name))?.takeIf { it.isNotBlank() }

val hasReleaseKey = secret("KEYSTORE_B64") != null || rootProject.file("release.keystore").exists()

android {
    namespace = "app.cendekia"
    compileSdk = 35

    defaultConfig {
        applicationId = "app.cendekia"
        minSdk = 26
        targetSdk = 35
        // Derived from the release tag so the APK can never disagree with the release it
        // was published under. Without a tag (local/PR builds), fall back to README.md's
        // "Rilis terbaru" line, then to a plain 1.0.0. The short commit hash names the
        // build (`versionNameSuffix`) so testers can tell two debug APKs apart.
        // `enforceVersionConsistency` in release.yml fails the tag build on any drift.
        val baseVersion = (System.getenv("CENDEKIA_VERSION")
            ?: Regex("""v1\.0\.\d+""").find(
                rootProject.file("README.md").takeIf { it.exists() }?.readText().orEmpty()
            )?.value?.removePrefix("v")
            ?: "1.0.0").removePrefix("v")
        versionCode = baseVersion.split(".").let { parts ->
            (parts.getOrNull(0)?.toIntOrNull() ?: 1) * 10_000 +
                (parts.getOrNull(1)?.toIntOrNull() ?: 0) * 100 +
                (parts.getOrNull(2)?.toIntOrNull() ?: 0)
        }
        versionName = baseVersion
        if (System.getenv("CENDEKIA_VERSION_SUFFIX") != null) {
            versionNameSuffix = System.getenv("CENDEKIA_VERSION_SUFFIX")
        }
        resourceConfigurations += listOf("id", "en")
        ndk { abiFilters += listOf("arm64-v8a") }
    }

    signingConfigs {
        if (hasReleaseKey) {
            create("release") {
                val storePath = System.getenv("KEYSTORE_PATH") ?: rootProject.file("release.keystore").absolutePath
                storeFile = file(storePath)
                storePassword = secret("KEYSTORE_PASSWORD") ?: ""
                keyAlias = secret("KEY_ALIAS") ?: "cendekia"
                keyPassword = secret("KEY_PASSWORD") ?: secret("KEYSTORE_PASSWORD") ?: ""
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            signingConfig = if (hasReleaseKey) signingConfigs.getByName("release") else signingConfigs.getByName("debug")
        }
        debug {
            applicationIdSuffix = ".debug"
            isMinifyEnabled = false
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions { jvmTarget = "17" }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    packaging {
        resources.excludes += setOf("/META-INF/{AL2.0,LGPL2.1}", "META-INF/DEPENDENCIES")
        jniLibs.useLegacyPackaging = false
    }
    lint {
        abortOnError = true
        warningsAsErrors = false
        disable += setOf("GradleDependency", "OldTargetApi", "UnusedResources")
        checkReleaseBuilds = true
    }
    androidResources {
        noCompress += listOf("cndm", "db", "json", "bin")
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.activity.compose)
    implementation(libs.androidx.lifecycle.runtime)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(platform(libs.compose.bom))
    implementation(libs.compose.ui)
    implementation(libs.compose.ui.graphics)
    implementation(libs.compose.ui.tooling.preview)
    implementation(libs.compose.material3)
    implementation(libs.compose.material.icons)
    debugImplementation(libs.compose.ui.tooling)
    implementation(libs.navigation.compose)
    implementation(libs.work.runtime)
    implementation(libs.datastore.prefs)
    implementation(libs.coil.compose)
    implementation(libs.coroutines.android)
    implementation(libs.androidx.annotation)
    implementation(libs.camera.core)
    implementation(libs.camera.camera2)
    implementation(libs.camera.lifecycle)
    implementation(libs.camera.view)
    implementation(libs.mlkit.barcode)
    implementation(libs.mlkit.text)
    implementation(libs.mlkit.translate)
    implementation(libs.mlkit.langid)
    implementation(libs.jna)
    implementation(libs.zxing.core)
    testImplementation(libs.junit)
}
