//! The sealed command file.
//!
//! The owner writes a command list, seals it and commits only the sealed file.
//! This build opens it, so the commands never appear in the repository, and a
//! file that did not come from the owner is refused.
//!
//! Two key pairs do the work:
//!
//! * Encryption is X25519 with ChaCha20-Poly1305. The owner seals to the public
//!   key, and only a build that holds the matching private key can open the
//!   file, so a changed or swapped file cannot be read.
//! * A signature is Ed25519 over the sealed bytes. The private signing key
//!   stays with the owner, and the build holds only the public half, so even a
//!   file that decrypts is refused unless the owner made it.
//!
//! `seal_commands.exe keygen` writes `command_keys.txt` with all four values.
//! `build.rs` copies `box_private` and `sign_public` from that file into the
//! build; the other two never leave the owner's machine.
//!
//! `command_keys.txt` is a small text file:
//!
//! ```text
//! box_private: <base64 32 bytes>
//! box_public:  <base64 32 bytes>
//! sign_private: <base64 32 bytes>
//! sign_public:  <base64 32 bytes>
//! ```
//!
//! This module is shared by the app and by `seal_commands.exe`, so it keeps its
//! own base64 helpers and does not use the rest of the program.

#![allow(dead_code)]

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use x25519_dalek::{PublicKey, StaticSecret};

/// The first line of a sealed file. A plain command list never starts with it.
pub const HEADER: &str = "powerguard-sealed-commands 1";

/// All four values from `command_keys.txt`. Only the owner keeps these.
pub struct Keys {
    pub box_private: [u8; 32],
    pub box_public: [u8; 32],
    pub sign_private: [u8; 32],
    pub sign_public: [u8; 32],
}

/// The two values the app needs: the private key that opens a file, and the
/// public key that checks who sealed it.
pub struct AppKeys {
    pub box_private: [u8; 32],
    pub sign_public: [u8; 32],
}

/// Standard base64 with padding.
pub fn b64(data: &[u8]) -> String {
    const TABLE: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    for chunk in data.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let n = (a << 16) | (b << 8) | c;
        out.push(TABLE[(n >> 18) as usize & 63] as char);
        out.push(TABLE[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 {
            TABLE[(n >> 6) as usize & 63] as char
        } else {
            '='
        });
        out.push(if chunk.len() > 2 {
            TABLE[n as usize & 63] as char
        } else {
            '='
        });
    }
    out
}

/// Decode standard base64, ignoring whitespace. `None` for anything else.
pub fn unb64(text: &str) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut buf: u32 = 0;
    let mut bits: u32 = 0;
    for c in text.chars() {
        let value = match c {
            'A'..='Z' => c as u32 - 'A' as u32,
            'a'..='z' => 26 + c as u32 - 'a' as u32,
            '0'..='9' => 52 + c as u32 - '0' as u32,
            '+' => 62,
            '/' => 63,
            '=' => break,
            c if c.is_whitespace() => continue,
            _ => return None,
        };
        buf = (buf << 6) | value;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push(((buf >> bits) & 0xff) as u8);
        }
    }
    Some(out)
}

/// Random bytes from Windows, for a new key pair, a one-off key and a nonce.
pub fn random(len: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; len];
    getrandom::getrandom(&mut buf).map_err(|e| format!("this PC could not make random bytes: {e}"))?;
    Ok(buf)
}

fn array<const N: usize>(bytes: Vec<u8>) -> Result<[u8; N], String> {
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| format!("expected {N} random bytes"))
}

/// A fresh pair of pairs: one for sealing, one for signing.
pub fn generate() -> Result<Keys, String> {
    let seed = random(64)?;
    let box_private: [u8; 32] = array(seed[..32].to_vec())?;
    let sign_private: [u8; 32] = array(seed[32..].to_vec())?;
    let box_public = PublicKey::from(&StaticSecret::from(box_private)).to_bytes();
    let sign_public = SigningKey::from_bytes(&sign_private)
        .verifying_key()
        .to_bytes();
    Ok(Keys {
        box_private,
        box_public,
        sign_private,
        sign_public,
    })
}

/// `command_keys.txt`, ready to write.
pub fn keys_text(keys: &Keys) -> String {
    format!(
        "# PowerGuard command keys.\n\
         # Keep this file private. It holds both private keys, so anyone with it\n\
         # can seal commands and open them. Never commit it.\n\
         #\n\
         # box_private and sign_public go into the build (build.rs reads them).\n\
         # sign_private and box_public are used by seal_commands.exe seal.\n\
         box_private: {}\n\
         box_public: {}\n\
         sign_private: {}\n\
         sign_public: {}\n",
        b64(&keys.box_private),
        b64(&keys.box_public),
        b64(&keys.sign_private),
        b64(&keys.sign_public)
    )
}

/// The value of one `name: value` line. Comment lines are skipped.
pub fn key_value(text: &str, name: &str) -> Option<String> {
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let Some((key, value)) = line.split_once(':') else {
            continue;
        };
        if key.trim() == name {
            let value = value.trim().to_string();
            if !value.is_empty() {
                return Some(value);
            }
        }
    }
    None
}

fn field<const N: usize>(text: &str, name: &str) -> Result<[u8; N], String> {
    let value = key_value(text, name).ok_or_else(|| format!("the file has no {name} line"))?;
    let bytes = unb64(&value).ok_or_else(|| format!("the {name} line is not valid base64"))?;
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| format!("the {name} line must hold {N} bytes"))
}

/// Read the four values from `command_keys.txt`.
pub fn keys_in(text: &str) -> Result<Keys, String> {
    Ok(Keys {
        box_private: field(text, "box_private")?,
        box_public: field(text, "box_public")?,
        sign_private: field(text, "sign_private")?,
        sign_public: field(text, "sign_public")?,
    })
}

/// The two values this build was made with. `Ok(None)` means the build has no
/// command keys, so it accepts a plain command file as before.
pub fn app_keys(box_private: &str, sign_public: &str) -> Result<Option<AppKeys>, String> {
    let (box_private, sign_public) = (box_private.trim(), sign_public.trim());
    if box_private.is_empty() && sign_public.is_empty() {
        return Ok(None);
    }
    if box_private.is_empty() || sign_public.is_empty() {
        return Err("only one command key is in this build".to_string());
    }
    let open = unb64(box_private).ok_or("the command private key in this build is not base64")?;
    let verify = unb64(sign_public).ok_or("the command signing key in this build is not base64")?;
    Ok(Some(AppKeys {
        box_private: open
            .as_slice()
            .try_into()
            .map_err(|_| "the command private key must be 32 bytes")?,
        sign_public: verify
            .as_slice()
            .try_into()
            .map_err(|_| "the command signing key must be 32 bytes")?,
    }))
}

/// True when the text is a sealed file rather than a plain list.
pub fn looks_sealed(text: &str) -> bool {
    text.trim_start_matches('\u{feff}')
        .trim_start()
        .starts_with("powerguard-sealed-commands")
}

/// Seal `plain` to `box_public` and sign it with `sign_private`, using fresh
/// random bytes for the one-off key and the nonce.
pub fn seal(plain: &[u8], box_public: &[u8; 32], sign_private: &[u8; 32]) -> Result<String, String> {
    let ephemeral = array(random(32)?)?;
    let nonce = array(random(12)?)?;
    seal_with(plain, box_public, sign_private, ephemeral, nonce)
}

/// The same, with the one-off key and the nonce given, so a test can repeat it.
pub fn seal_with(
    plain: &[u8],
    box_public: &[u8; 32],
    sign_private: &[u8; 32],
    ephemeral: [u8; 32],
    nonce: [u8; 12],
) -> Result<String, String> {
    let shared = StaticSecret::from(ephemeral).diffie_hellman(&PublicKey::from(*box_public));
    let cipher = ChaCha20Poly1305::new(Key::from_slice(shared.as_bytes()));
    let data = cipher
        .encrypt(Nonce::from_slice(&nonce), plain)
        .map_err(|_| "the commands could not be encrypted".to_string())?;
    let sender = PublicKey::from(&StaticSecret::from(ephemeral)).to_bytes();
    let mut signed = Vec::with_capacity(32 + 12 + data.len());
    signed.extend_from_slice(&sender);
    signed.extend_from_slice(&nonce);
    signed.extend_from_slice(&data);
    let signature = SigningKey::from_bytes(sign_private).sign(&signed);
    Ok(format!(
        "{HEADER}\nkey: {}\nnonce: {}\nsig: {}\ndata: {}\n",
        b64(&sender),
        b64(&nonce),
        b64(&signature.to_bytes()),
        b64(&data)
    ))
}

/// Check who sealed the file, then open it.
pub fn open(text: &str, box_private: &[u8; 32], sign_public: &[u8; 32]) -> Result<Vec<u8>, String> {
    if !looks_sealed(text) {
        return Err("the file is not sealed".to_string());
    }
    let sender: [u8; 32] = field(text, "key")?;
    let nonce: [u8; 12] = field(text, "nonce")?;
    let signature: [u8; 64] = field(text, "sig")?;
    let data = unb64(&key_value(text, "data").ok_or("the file has no data line")?)
        .ok_or("the data line is not valid base64")?;
    let mut signed = Vec::with_capacity(32 + 12 + data.len());
    signed.extend_from_slice(&sender);
    signed.extend_from_slice(&nonce);
    signed.extend_from_slice(&data);
    let key = VerifyingKey::from_bytes(sign_public)
        .map_err(|e| format!("the signing key in this build is broken: {e}"))?;
    key.verify(&signed, &Signature::from_bytes(&signature))
        .map_err(|_| "the file is not signed by the owner's key".to_string())?;
    let shared = StaticSecret::from(*box_private).diffie_hellman(&PublicKey::from(sender));
    let cipher = ChaCha20Poly1305::new(Key::from_slice(shared.as_bytes()));
    cipher
        .decrypt(Nonce::from_slice(&nonce), data.as_slice())
        .map_err(|_| "the file cannot be opened with this build's key".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys() -> Keys {
        let box_private = [3u8; 32];
        let sign_private = [9u8; 32];
        Keys {
            box_private,
            box_public: PublicKey::from(&StaticSecret::from(box_private)).to_bytes(),
            sign_private,
            sign_public: SigningKey::from_bytes(&sign_private)
                .verifying_key()
                .to_bytes(),
        }
    }

    #[test]
    fn base64_round_trips_and_rejects_junk() {
        let bytes: Vec<u8> = (0..=255u8).collect();
        assert_eq!(unb64(&b64(&bytes)), Some(bytes));
        assert_eq!(unb64("aGVsbG8="), Some(b"hello".to_vec()));
        assert!(unb64("not base64!").is_none());
    }

    #[test]
    fn a_sealed_file_opens_with_the_matching_keys() {
        let k = keys();
        let text = "print('hello')\n".to_string();
        let sealed = seal_with(text.as_bytes(), &k.box_public, &k.sign_private, [5u8; 32], [1u8; 12])
            .unwrap();
        assert!(looks_sealed(&sealed));
        assert!(!sealed.contains("hello"));
        let open = open(&sealed, &k.box_private, &k.sign_public).unwrap();
        assert_eq!(String::from_utf8(open).unwrap(), text);
    }

    /// Flip the last character of the data line, the way a hand edit would.
    fn tamper(sealed: &str) -> String {
        sealed
            .lines()
            .map(|line| match line.strip_prefix("data: ") {
                Some(data) => {
                    let mut data = data.to_string();
                    let last = data.pop().unwrap_or('A');
                    data.push(if last == 'A' { 'B' } else { 'A' });
                    format!("data: {data}")
                }
                None => line.to_string(),
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    #[test]
    fn a_changed_file_is_refused_by_the_signature() {
        let k = keys();
        let sealed =
            seal_with(b"echo hi", &k.box_public, &k.sign_private, [5u8; 32], [1u8; 12]).unwrap();
        let changed = tamper(&sealed);
        assert_ne!(changed, sealed);
        let err = open(&changed, &k.box_private, &k.sign_public).unwrap_err();
        assert!(err.contains("signed") || err.contains("base64"));
    }

    #[test]
    fn another_build_cannot_open_the_file() {
        let k = keys();
        let sealed =
            seal_with(b"echo hi", &k.box_public, &k.sign_private, [5u8; 32], [1u8; 12]).unwrap();
        let other = [77u8; 32];
        assert!(open(&sealed, &other, &k.sign_public).is_err());
    }

    #[test]
    fn a_plain_file_is_not_sealed() {
        assert!(!looks_sealed("ipconfig /flushdns\n"));
        assert!(open("ipconfig /flushdns\n", &[0u8; 32], &[0u8; 32]).is_err());
    }
}
