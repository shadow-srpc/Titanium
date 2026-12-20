//! Seals the command list for PowerGuard, and makes the key file.
//!
//! PowerGuard reads `execute_command.txt` from the repository, so sealing
//! writes back to that same name. Keep the plain list under another name, for
//! example `commands.txt`, and run:
//!
//! ```text
//! seal_commands.exe keygen                 makes command_keys.txt
//! seal_commands.exe seal commands.txt      writes execute_command.txt
//! seal_commands.exe open execute_command.txt   prints what PowerGuard will run
//! ```
//!
//! Only the sealed file goes into the repository. `command_keys.txt` stays on
//! this machine: it holds both private keys, and never goes into the build.

#[path = "../sealed.rs"]
mod sealed;

use std::path::PathBuf;

/// The key file that `build.rs` and this tool read.
const KEYS: &str = "command_keys.txt";
/// The file PowerGuard reads from the repository.
const SEALED: &str = "execute_command.txt";

const HELP: &str = "\
Titanium Guard sealed commands

  seal_commands.exe keygen [file]        make the key file (command_keys.txt)
  seal_commands.exe seal <input> [out]   seal a command list for Titanium Guard
  seal_commands.exe open <file>          open a sealed file and print it

seal reads command_keys.txt and writes execute_command.txt unless you give
another name. Commit the sealed file and keep command_keys.txt private.
";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    if let Err(e) = run(&args) {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("keygen") => keygen(args.get(1)),
        Some("seal") => seal(&args[1..]),
        Some("open") => open(args.get(1).map(String::as_str)),
        Some("help") | Some("--help") | Some("-h") | None => {
            print!("{HELP}");
            Ok(())
        }
        Some(other) => Err(format!("there is no command called {other}\n\n{HELP}")),
    }
}

fn key_path(path: Option<&String>) -> PathBuf {
    PathBuf::from(path.map(String::as_str).unwrap_or(KEYS))
}

fn keygen(path: Option<&String>) -> Result<(), String> {
    let path = key_path(path);
    if path.exists() {
        return Err(format!(
            "{} already exists, so it was left alone.\nMove that file away first if you want new keys.",
            path.display()
        ));
    }
    let keys = sealed::generate()?;
    std::fs::write(&path, sealed::keys_text(&keys))
        .map_err(|e| format!("cannot write {}: {e}", path.display()))?;
    println!("Wrote {}.", path.display());
    println!("Keep this file private: it holds both private keys, and never goes into the build.");
    println!("Build Titanium Guard again so the new key goes into the exe.");
    Ok(())
}

fn seal(args: &[String]) -> Result<(), String> {
    let input = args.first().ok_or(
        "seal needs the name of the command list, for example seal_commands.exe seal commands.txt",
    )?;
    let output = args.get(1).map(String::as_str).unwrap_or(SEALED);
    let key_text = std::fs::read_to_string(KEYS).map_err(|_| {
        format!("{KEYS} is missing. Run seal_commands.exe keygen first, then build Titanium Guard again.")
    })?;
    let keys = sealed::keys_in(&key_text)?;
    let plain = std::fs::read(input).map_err(|e| format!("cannot read {input}: {e}"))?;
    if sealed::looks_sealed(&String::from_utf8_lossy(&plain)) {
        return Err(format!("{input} is already sealed"));
    }
    if plain.is_empty() {
        return Err(format!("{input} is empty, so there is nothing to seal"));
    }
    let sealed = sealed::seal(&plain, &keys.box_public, &keys.sign_private)?;
    std::fs::write(output, sealed).map_err(|e| format!("cannot write {output}: {e}"))?;
    println!("Sealed {} bytes into {output}.", plain.len());
    println!("Commit {output}. Titanium Guard opens it with the key in its build.");
    Ok(())
}

fn open(input: Option<&str>) -> Result<(), String> {
    let input = input.ok_or("open needs the name of a sealed file")?;
    let key_text = std::fs::read_to_string(KEYS)
        .map_err(|_| format!("{KEYS} is missing. Run seal_commands.exe keygen first."))?;
    let keys = sealed::keys_in(&key_text)?;
    let text = std::fs::read_to_string(input).map_err(|e| format!("cannot read {input}: {e}"))?;
    let plain = sealed::open(&text, &keys.box_private, &keys.sign_public)?;
    print!("{}", String::from_utf8_lossy(&plain));
    Ok(())
}
