plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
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
        versionCode = 53
        versionName = "0.43.0"
    }

    buildTypes {
        release {
            isMinifyEnabled = false
            // Signed with the debug key so a release APK builds without a keystore.
            // Make your own keystore before you share the app.
            signingConfig = signingConfigs.getByName("debug")
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = "17"
    }
}

dependencies {
    implementation("androidx.core:core-ktx:1.13.1")
    implementation("androidx.appcompat:appcompat:1.6.1")
    implementation("com.google.android.material:material:1.12.0")
}
