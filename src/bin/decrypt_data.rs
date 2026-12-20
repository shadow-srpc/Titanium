//! Reads the encrypted details in PowerGuard reports and suggestions.
//!
//! Every report or suggestion keeps the words the user typed in plain text,
//! because they are posted in a public GitHub issue. The technical details and
//! logs sit in encrypted `PGENC1:` blocks. This tool reads your local private
//! key file and turns those blocks back into plain text.
//!
//! Use it on `data.txt`, or on any saved report file, or paste an issue body
//! into a file and pass it:
//!
//! ```text
//! decrypt-data.exe                 reads data.txt, tmp_data.txt and saved reports
//! decrypt-data.exe data.txt        reads that file
//! decrypt-data.exe reports\        reads every .txt file in that folder
//! ```
//!
//! The plain text is printed and written beside each input file with the name
//! `<name>.decrypted.txt`.

use std::fs;
use std::path::{Path, PathBuf};

#[path = "../report_crypto.rs"]
mod report_crypto;

/// Read the private key that opens report blocks from a local file.
///
/// The key is never built into the tool and is never committed to the
/// repository. It can sit in the current folder, next to the tool, in `src/`,
/// in `%APPDATA%\PowerGuard\`, or at the path in
/// `POWERGUARD_REPORT_KEY_FILE`.
fn private_key() -> Result<[u8; 32], String> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    if let Some(path) = std::env::var_os("POWERGUARD_REPORT_KEY_FILE") {
        if !path.is_empty() {
            candidates.push(PathBuf::from(path));
        }
    }
    let mut folders = vec![PathBuf::from("."), PathBuf::from("src")];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            folders.push(dir.to_path_buf());
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        folders.push(PathBuf::from(appdata).join("PowerGuard"));
    }
    for folder in folders {
        let path = folder.join("report_private_key.txt");
        if !candidates.iter().any(|candidate| candidate == &path) {
            candidates.push(path);
        }
    }
    for path in candidates {
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let text: String = raw
            .lines()
            .map(str::trim)
            .filter(|line| !line.is_empty() && !line.starts_with('#'))
            .collect::<Vec<_>>()
            .join("");
        if text.is_empty() {
            continue;
        }
        return report_crypto::key32(&text).map_err(|e| format!("{}: {e}", path.display()));
    }
    Err("report_private_key.txt was not found. Put it in the current folder, the tool folder, src/ or the POWERGUARD_REPORT_KEY_FILE path.".to_string())
}

fn usage() {
    println!("Titanium Guard decrypt-data");
    println!("Decrypts the technical details in Titanium Guard bug reports and suggestions.");
    println!();
    println!("Usage:");
    println!("  decrypt-data.exe               reads data.txt, tmp_data.txt and saved reports");
    println!("  decrypt-data.exe FILE...       reads those files or folders");
    println!();
    println!("Plain text is printed here and saved as <name>.decrypted.txt beside the input.");
}

fn txt_files_in(dir: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut files: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            let name = path
                .file_name()
                .map(|n| n.to_string_lossy().to_ascii_lowercase())
                .unwrap_or_default();
            path.is_file()
                && name.ends_with(".txt")
                && !name.ends_with(".decrypted.txt")
        })
        .collect();
    files.sort();
    files
}

fn add_target(targets: &mut Vec<PathBuf>, path: PathBuf) {
    if !path.exists() {
        return;
    }
    let key = path.to_string_lossy().to_ascii_lowercase();
    if targets
        .iter()
        .any(|p| p.to_string_lossy().to_ascii_lowercase() == key)
    {
        return;
    }
    if path.is_dir() {
        for file in txt_files_in(&path) {
            add_target(targets, file);
        }
    } else {
        targets.push(path);
    }
}

fn default_targets() -> Vec<PathBuf> {
    let mut targets = Vec::new();
    // The current folder, then the folder that holds this tool.
    for name in ["data.txt", "tmp_data.txt"] {
        add_target(&mut targets, PathBuf::from(name));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            for name in ["data.txt", "tmp_data.txt"] {
                add_target(&mut targets, dir.join(name));
            }
        }
    }
    if let Some(appdata) = std::env::var_os("APPDATA") {
        add_target(
            &mut targets,
            PathBuf::from(appdata).join("PowerGuard").join("reports"),
        );
    }
    targets
}

/// Decrypt one file. Returns how many blocks were read.
fn decrypt_file(path: &Path, private: &[u8; 32]) -> Result<usize, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let mut tokens = report_crypto::tokens(&text);
    // A file may hold nothing but one block, with or without the PGENC1: prefix.
    if tokens.is_empty() {
        let trimmed = text.trim().trim_matches('"');
        if !trimmed.is_empty() {
            if let Ok(plain) = report_crypto::open(trimmed, private) {
                let out_path = output_path(path);
                fs::write(&out_path, &plain)
                    .map_err(|e| format!("cannot write {}: {e}", out_path.display()))?;
                println!("=== {} ===", path.display());
                println!("{plain}");
                println!("Saved to {}", out_path.display());
                return Ok(1);
            }
        }
        println!("=== {} ===", path.display());
        println!("No encrypted blocks were found.");
        return Ok(0);
    }
    let mut out = String::new();
    let mut ok = 0usize;
    for (i, token) in tokens.drain(..).enumerate() {
        match report_crypto::open(&token, private) {
            Ok(plain) => {
                ok += 1;
                if !out.is_empty() {
                    out.push_str("\n\n");
                }
                out.push_str(&format!("--- block {} ---\n{plain}", i + 1));
            }
            Err(e) => {
                if !out.is_empty() {
                    out.push_str("\n\n");
                }
                out.push_str(&format!("--- block {} ---\n[Could not decrypt: {e}]", i + 1));
            }
        }
    }
    let out_path = output_path(path);
    fs::write(&out_path, &out).map_err(|e| format!("cannot write {}: {e}", out_path.display()))?;
    println!("=== {} ===", path.display());
    println!("{out}");
    println!("Saved to {}", out_path.display());
    Ok(ok)
}

fn output_path(path: &Path) -> PathBuf {
    let stem = path
        .file_stem()
        .map(|s| s.to_string_lossy().to_string())
        .unwrap_or_else(|| "report".to_string());
    let name = format!("{stem}.decrypted.txt");
    match path.parent() {
        Some(dir) if !dir.as_os_str().is_empty() => dir.join(name),
        _ => PathBuf::from(name),
    }
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if args.iter().any(|a| a == "--help" || a == "-h" || a == "/?") {
        usage();
        return;
    }
    let private = match private_key() {
        Ok(key) => key,
        Err(e) => {
            eprintln!("Cannot read the private key: {e}");
            std::process::exit(1);
        }
    };
    let mut targets = Vec::new();
    if args.is_empty() {
        for path in default_targets() {
            add_target(&mut targets, path);
        }
        if targets.is_empty() {
            usage();
            println!();
            println!("No data.txt or saved report files were found here.");
            return;
        }
    } else {
        for arg in &args {
            add_target(&mut targets, PathBuf::from(arg));
        }
        if targets.is_empty() {
            eprintln!("No matching files were found.");
            std::process::exit(1);
        }
    }
    let mut total = 0usize;
    let mut failed = 0usize;
    for path in &targets {
        match decrypt_file(path, &private) {
            Ok(blocks) => {
                total += blocks;
                if blocks == 0 {
                    failed += 1;
                }
            }
            Err(e) => {
                eprintln!("{e}");
                failed += 1;
            }
        }
    }
    println!();
    println!("Done. {total} encrypted block(s) read from {} file(s).", targets.len());
    if failed > 0 && total == 0 {
        std::process::exit(1);
    }
}
