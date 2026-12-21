# Development

This page is for people who build PowerGuard, run its tests or change the source. The repository rules are in [AGENTS.md](../AGENTS.md).

## Requirements

- Rust with Cargo.
- Windows for the desktop build.
- The Android SDK and Gradle for the phone app.

## Build and run

From the repository root:

```text
cargo check --all-targets
cargo test
cargo build
```

`cargo check --all-targets` is the fastest full check. `cargo test` runs the unit tests. `cargo build` makes a debug build for a quick look.

For a release:

```text
make-release.cmd
```

The script makes:

- `target\release\TitaniumGuard.exe`
- `target\release\Titanium Guard Installer.exe`
- `target\release\Titanium Guard Uninstaller.exe`
- `target\release\updater.exe`
- `target\release\test-updater.exe`

`test-updater.exe` is a test copy. Do not upload it with a release.

For the Android app:

```text
make-apk.cmd
```

The APK lands in `android\TitaniumGuard.apk`.

## If the app is running

Cargo cannot replace a running exe. Quit PowerGuard first, or build into another folder:

```text
set CARGO_TARGET_DIR=target\rel-tmp
cargo build --release --bins
```

## Where the code lives

| File | Role |
| --- | --- |
| `src/main.rs` | The app: settings, monitoring, alarms, tray, updates, UI. |
| `src/bin/installer.rs` | The setup wizard. |
| `src/bin/uninstaller.rs` | The uninstaller. |
| `src/bin/updater.rs` | The update helper and progress window. |
| `src/bin/seal_commands.rs` | Seals `execute_command.txt`. |
| `src/brand.rs` | Names, paths and brand values. |
| `src/host.rs` | The browser extension's native messaging host. |
| `src/lock_ui.rs` | The app lock screen. |
| `src/loading.rs` | The loading indicator. |
| `src/payload.rs` | The embedded `payload/` tree. |
| `src/sealed.rs` | Encryption and signing for commands. |
| `src/setup_shared.rs` | Install and uninstall work shared by the setup programs. |
| `src/shell.rs` | Shortcuts and the icon cache. |
| `src/uninstall_ui.rs` | The shared uninstall screen. |
| `build.rs` | Bakes the icon, brand and payload into the exes. |
| `payload/` | Artwork and fonts shipped inside every exe. |
| `extension/` | The browser extension. |
| `android/` | The Android Gradle project. |

`src/main.rs` is large. Use its banner comments to find a section. The line numbers in `AGENTS.md` move, so use the banner as the source of truth.

## Tests

Run the full test suite:

```text
cargo test
```

The suite covers the five programs. A failure names the test. Fix the cause, then run the same test again.

Run the app checks after a change:

```text
cargo check --all-targets
```

For a narrow change, one targeted test is enough. Do not weaken a test to make it pass.

## Documentation

The user docs live in `docs/`. They follow the four Diátaxis types:

- Tutorials: teach a new user.
- How-to guides: solve a task.
- Reference: describe the product.
- Explanation: give background.

Keep the same terms as the app. Use UK English. Do not use em dashes.

The source documents at the repository root are:

- `README.md`: the short feature list.
- `CUSTOMISING.md`: every setting and default.
- `UPDATING.md`: release steps.
- `AGENTS.md`: repository rules.

## Release

The short version:

1. Bump the version in `Cargo.toml`.
2. Run `make-release.cmd`.
3. Create a release tagged `v<version>`.
4. Attach `TitaniumGuard.exe` and `updater.exe`.
5. Publish the release.

For beta, silent fixes, `update.json` and signing, see [UPDATING.md](../UPDATING.md).

## Rebranding

Edit `brand.toml` and rebuild. The name feeds window titles, the tray, shortcuts, the install folder, the exe name, the data folder, the logon task and the update repository.

Use `previous_names` to keep data after a rename.

## Repository rules

- UK English: colour, behaviour, licence.
- No em dashes. Use a full stop, a comma or a bracket.
- Short sentences, active voice.
- Comments explain why a thing is done, not what the line says.
- One change, one commit. The message is one long sentence that says why, with no prefix such as `feat:`.
- Prove a claim before you write it. If you did not run it, say so.

## Related

- [Architecture](architecture.md)
- [UPDATING.md](../UPDATING.md)
- [AGENTS.md](../AGENTS.md)
- [CUSTOMISING.md](../CUSTOMISING.md)
