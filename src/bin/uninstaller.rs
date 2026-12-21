//! PowerGuard uninstaller. Removes the shortcuts, the Settings > Apps entry
//! and the program files, then deletes itself and its folder.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]

#[path = "../brand.rs"]
mod brand;

#[path = "../github_public.rs"]
mod github_public;

#[path = "../shell.rs"]
mod shell;

#[path = "../payload.rs"]
mod payload;

#[path = "../setup_shared.rs"]
mod setup;

#[path = "../uninstall_ui.rs"]
mod uninstall_ui;

fn main() -> eframe::Result<()> {
    uninstall_ui::run()
}
