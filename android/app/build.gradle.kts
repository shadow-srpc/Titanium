import java.io.File
import java.security.MessageDigest
import org.jetbrains.kotlin.gradle.tasks.KotlinCompile

plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
}

val appVersionCode = 57
val appVersionName = "0.43.3"
val expectedSigningCert = (
    System.getenv("POWERGUARD_SIGNING_CERT_SHA256")
        ?: (project.findProperty("powerguard.signingCertSha256") as String? ?: "")
    ).trim().lowercase()

// Keep generated source outside the synced project folder, so file-sync tools
// cannot lock the file while Gradle rewrites it.
val generatedIntegrityDir = file(
    File(
        System.getProperty("java.io.tmpdir"),
        "powerguard-android-integrity-${projectDir.absolutePath.hashCode()}"
    )
)

val generateIntegrityBaseline = tasks.register("generateIntegrityBaseline") {
    val assetsDir = file("src/main/assets")
    val outputDir = generatedIntegrityDir
    inputs.dir(assetsDir)
    outputs.dir(outputDir)
    doLast {
        fun sha256(file: File): String {
            val md = MessageDigest.getInstance("SHA-256")
            file.inputStream().use { input ->
                val buffer = ByteArray(8192)
                while (true) {
                    val read = input.read(buffer)
                    if (read < 0) break
                    md.update(buffer, 0, read)
                }
            }
            return md.digest().joinToString("") { "%02x".format(it) }
        }

        val entries = assetsDir.walkTopDown()
            .filter { it.isFile }
            .sortedBy { it.relativeTo(assetsDir).invariantSeparatorsPath }
            .joinToString("\n") { file ->
                val path = file.relativeTo(assetsDir).invariantSeparatorsPath
                "        \"$path\" to \"${sha256(file)}\","
            }
        val out = File(outputDir, "com/shadow/powerguard/IntegrityBaseline.kt")
        out.parentFile.mkdirs()
        out.writeText(
            """
            |package com.shadow.powerguard
            |
            |/** Generated from the build inputs. Do not edit. */
            |internal object IntegrityBaseline {
            |    const val PACKAGE_NAME = "com.shadow.powerguard"
            |    const val VERSION_CODE = $appVersionCode
            |    const val VERSION_NAME = "$appVersionName"
            |    const val SIGNING_CERT_SHA256 = "$expectedSigningCert"
            |    val ASSETS: Map<String, String> = linkedMapOf(
            |$entries
            |    )
            |}
            |""".trimMargin()
        )
    }
}

val releaseKeystore = System.getenv("POWERGUARD_KEYSTORE")
val releaseStorePassword = System.getenv("POWERGUARD_STORE_PASSWORD") ?: ""
val releaseKeyAlias = System.getenv("POWERGUARD_KEY_ALIAS") ?: "powerguard"
val releaseKeyPassword = System.getenv("POWERGUARD_KEY_PASSWORD") ?: releaseStorePassword
val useReleaseKeystore = !releaseKeystore.isNullOrBlank() && File(releaseKeystore).isFile
if (!useReleaseKeystore && gradle.startParameter.taskNames.any {
        it.contains("Release", ignoreCase = true)
    }
) {
    logger.warn(
        "PowerGuard: release build has no POWERGUARD_KEYSTORE. It will use the debug key. " +
            "Set POWERGUARD_KEYSTORE, POWERGUARD_STORE_PASSWORD, POWERGUARD_KEY_ALIAS, " +
            "POWERGUARD_KEY_PASSWORD and POWERGUARD_SIGNING_CERT_SHA256 before sharing a release."
    )
}

android {
    namespace = "com.shadow.powerguard"
    compileSdk = 34

    defaultConfig {
        applicationId = "com.shadow.powerguard"
        minSdk = 26
        targetSdk = 34
        // The Android app has its own version, because it changes on its own
        // schedule. The release check compares this name with the GitHub tag.
        versionCode = appVersionCode
        versionName = appVersionName
    }

    signingConfigs {
        if (useReleaseKeystore) {
            create("release") {
                storeFile = file(releaseKeystore!!)
                storePassword = releaseStorePassword
                keyAlias = releaseKeyAlias
                keyPassword = releaseKeyPassword
            }
        }
    }

    buildTypes {
        release {
            isMinifyEnabled = true
            isShrinkResources = true
            proguardFiles(
                getDefaultProguardFile("proguard-android-optimize.txt"),
                "proguard-rules.pro"
            )
            // Use a real release keystore when the build machine supplies one.
            // The debug key remains as a local fallback for test builds only.
            signingConfig = if (useReleaseKeystore) {
                signingConfigs.getByName("release")
            } else {
                signingConfigs.getByName("debug")
            }
        }
    }

    sourceSets["main"].java.srcDir(generatedIntegrityDir)

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }

    packaging {
        resources {
            excludes += setOf(
                "META-INF/*.kotlin_module",
                "META-INF/*.version",
                "**/*.kotlin_metadata"
            )
        }
    }
}

tasks.withType<KotlinCompile>().configureEach {
    dependsOn(generateIntegrityBaseline)
}

tasks.named("preBuild") {
    dependsOn(generateIntegrityBaseline)
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.6.1")
    implementation("com.google.android.material:material:1.12.0")
}
