# Titanium Guard Android security notes

This audit covers the Android app source in this folder. It lists what the app
now does, what was tested, and what a phone app cannot protect against.

## 1. Protective posture

### Startup integrity and updater

- `build.gradle.kts` hashes every file in `src/main/assets` during the build and
  generates `IntegrityBaseline.kt`. The baseline includes the package name,
  version code, version name and an optional signing certificate pin.
- `Integrity.kt` runs on every process start, before screens and services do
  sensitive work. It hashes the bundled assets, checks for missing, changed or
  unexpected files, checks the build metadata and checks the APK signing
  certificate.
- A mismatch halts the battery watch and alarm services, blocks the screens
  and opens `IntegrityActivity`. The warning names each changed item.
- The release signing certificate can be pinned with
  `POWERGUARD_SIGNING_CERT_SHA256`. Without a pin, the first run records the
  certificate and later runs compare against it.
- The update registry in `Integrity.kt` stores the version, APK SHA-256 and
  signer of an update that `Updater.kt` verified. The next start consumes that
  record and refreshes the stored baseline. A normal signed update also passes
  because the new APK carries its own compiled baseline. A changed baseline
  without a valid update record raises a warning.
- `Updater.kt` downloads only over HTTPS from GitHub hosts. It verifies the
  GitHub asset digest when present, checks the APK package name and signing
  certificate against the running app, stores the APK in the app's private
  `downloads` folder, and rechecks the path and signature before calling the
  system installer. Failed files are deleted.
- The exported launcher screen no longer accepts an arbitrary APK path from an
  intent. It only accepts a verified file inside the app's private download
  folder.

### App lock and encrypted storage

- `Vault.kt` uses PBKDF2-HMAC-SHA256 with a random 32-byte per-install salt,
  210,000 rounds and stored KDF parameters. The 64-byte output is split into a
  verifier key and a file key, so the file key or raw PBKDF2 output is never
  written to preferences.
- The verifier is an HMAC over a random 32-byte device secret. Android Keystore
  wraps that secret with a non-exportable AES-GCM key, so a copy of the
  preferences alone is not enough to test PIN guesses on another device.
- Each encrypted file (`history.json`, `events.json`, `reminders.json`) uses
  AES-256-GCM with its own random salt and IV. The file key is derived from the
  password key and the file salt with HMAC-SHA256. The header is
  `PG2:<iterations>:<salt>:<iv>:<cipher>`.
- The key is held in memory only after a correct PIN and is lost on reboot or
  **Lock now**. With the lock on, the app refuses to read plaintext data files
  and refuses to write when no key is loaded. Old `PG1` files are migrated on
  the first unlock.
- Settings credentials (GitHub token and webhook addresses) are wrapped with a
  separate Android Keystore key before they are written to SharedPreferences.
  Old plaintext values are upgraded when they are read.
- With the app lock off, the three data files and `debug.log` are plain text in
  the app's private folder, as before.

### Build and binary hardening

- Release builds enable `isMinifyEnabled` and `isShrinkResources`. R8 uses
  `proguard-android-optimize.txt` plus `proguard-rules.pro`.
- `proguard-rules.pro` keeps manifest entry points, the integrity and crypto
  classes, and annotations/line numbers for crash reports. It hides source
  file names and removes `android.util.Log` and Kotlin console print calls from
  release builds.
- Release signing reads `POWERGUARD_KEYSTORE`, `POWERGUARD_STORE_PASSWORD`,
  `POWERGUARD_KEY_ALIAS`, `POWERGUARD_KEY_PASSWORD` and
  `POWERGUARD_SIGNING_CERT_SHA256`. If no keystore is supplied, the build logs
  a warning and falls back to the debug key for local testing.
- No native libraries are packaged. There is no separate NDK debug symbol
  payload.

### Network security

- `AndroidManifest.xml` sets `usesCleartextTraffic="false"` and points to
  `res/xml/network_security_config.xml`.
- The network security config denies cleartext by default and trusts only
  system CAs.
- `github.com` and `api.github.com` are pinned to the current Sectigo issuing
  CA plus a backup root. `raw.githubusercontent.com`,
  `objects.githubusercontent.com` and `release-assets.githubusercontent.com`
  are pinned to the current Let's Encrypt issuing CA plus a backup root. The
  pin sets expire on 30 June 2027, after which Android falls back to normal CA
  validation instead of bricking update checks.
- `api.pwnedpasswords.com` is limited to HTTPS with system CAs.
- Webhooks are HTTPS only and do not follow redirects. Update and report API
  calls do not follow redirects, which avoids leaking a bearer token to another
  host. Download redirects are limited to HTTPS GitHub hosts. The token is sent
  only to exact GitHub or GitHub content host names, not to lookalike domains.
- The leak check still sends only the first five characters of a SHA-1 hash.

### Permissions, components and data exposure

- Backup and device transfer are disabled with `allowBackup="false"`,
  `fullBackupContent="false"` and `data_extraction_rules.xml`.
- `MainActivity` and `BootReceiver` are the only exported components.
  `BootReceiver` only accepts the protected system boot and package-replaced
  broadcasts. Services, the FileProvider and all other screens are not
  exported. The FileProvider exposes only the private `downloads` folder.
- `DebugLog` redacts bearer tokens, GitHub tokens, common secret fields and
  webhook URLs before writing, and limits each entry. Bug reports apply the
  same redaction to user text, crash summaries and attached log lines.
- `Report.kt` still creates public GitHub issues only when the user chooses to
  report a problem. Automatic reports are off by default.

## 2. Checks run

- `gradle assembleDebug`: passed.
- `gradle assembleRelease -x lintVitalAnalyzeRelease -x lintVitalRelease`:
  passed. R8 shrinking, resource shrinking and packaging completed.
- Release lint was skipped because this machine could not download the lint
  Gradle artifact. Run `gradle lintVitalRelease` on a machine with Maven access.
- The release APK was inspected with `aapt2` and `apksigner`: R8 reduced the APK
  to about 3.8 MB, the network, backup and component attributes are present,
  and the APK signature verifies. It was signed with the local debug key
  because no release keystore was set.
- The APK was not installed on a phone or emulator, so the warning screen, the
  PIN migration, Keystore wrapping, certificate pins and mass update paths were
  not exercised on a real Android runtime.

## 3. Dependency audit

Current pinned versions:

| Component | Version | Note |
| --- | --- | --- |
| Android Gradle Plugin | 8.5.2 | Older than the current 2026 line. |
| Kotlin Android plugin | 1.9.24 | Older than the current 2026 line. |
| `androidx.core:core-ktx` | 1.13.1 | No advisory found in a quick public lookup; newer 1.15/1.16+ releases exist. |
| `androidx.appcompat:appcompat` | 1.6.1 | No advisory found in a quick public lookup; 1.7.1 and 1.8.0 exist. |
| `com.google.android.material:material` | 1.12.0 | No advisory found in a quick public lookup; 1.14.0 exists. |
| Gradle | 8.7 | Build-time only. |

No application third-party SDKs, analytics, ads, WebViews or network libraries
are present. Network code uses the platform `HttpURLConnection` and TLS stack.
Updating AndroidX, Material, AGP and Kotlin should be done in a build with
Maven access, then the APK should be rebuilt and the baseline regenerated.
Automated dependency scanning (for example OWASP Dependency-Check or a Maven
vulnerability feed) should be run in CI.

## 4. Remaining client-side limits

- Client-side integrity checks cannot stop an attacker who can patch the app
  and re-sign it with their own key. The optional build-time signing pin and
  Android's own APK signature verification are the main defences. A first run
  without a pin trusts on first use (TOFU), so set `POWERGUARD_SIGNING_CERT_SHA256`
  for releases.
- The app has no server-side attestation, Play Integrity check or remote
  verification. A rooted or compromised device can read memory and bypass app
  checks.
- When the app lock is off, local data is plain text. A four-digit PIN is still
  weak against an attacker who can copy the encrypted files and brute force the
  PIN offline, even with 210,000 PBKDF2 rounds. The Keystore device secret makes
  that harder on another device, but it does not make a short PIN strong.
- Debug logs and pending automatic bug reports are stored as plain text in the
  app's private folder after redaction. They can contain device model, Android
  version and app error messages.
- User-supplied webhook hosts cannot be pinned to a known certificate, because
  any HTTPS host is allowed. They still get normal system CA validation and no
  cleartext.
- The GitHub token and webhook encryption depends on the device Keystore. If
  the Keystore key is invalidated or the app data is moved without it, those
  saved values cannot be read and must be entered again. The vault data stays
  locked in the same situation, as it would with a lost PIN.
- The pinned certificate chains expire and rotate. Recheck the GitHub pins
  before 30 June 2027 and update the network security config and expiry.
- The release build currently falls back to the debug signing key when no
  release keystore is supplied. Do not distribute an APK built that way.
- Release lint was not run in this offline environment.
