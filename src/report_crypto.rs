//! Public-key encryption for report details.
//!
//! The app keeps only the public key and encrypts the technical details of a
//! bug report or suggestion with it. The decryption tool holds the private key
//! and reads them back. The scheme is X25519 with a fresh one-off key for each
//! message, then ChaCha20-Poly1305.
//!
//! A sealed block is one line:
//!
//! ```text
//! PGENC1:<base64 of ephemeral public key (32 bytes) + nonce (12 bytes) + cipher text>
//! ```

#![allow(dead_code)]

use chacha20poly1305::aead::{Aead, KeyInit};
use chacha20poly1305::{ChaCha20Poly1305, Key, Nonce};
use x25519_dalek::{PublicKey, StaticSecret};

/// The start of every encrypted block.
pub const TOKEN_PREFIX: &str = "PGENC1:";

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

/// Decode a base64 key from a config file or the key file.
pub fn key32(text: &str) -> Result<[u8; 32], String> {
    let bytes = unb64(text).ok_or_else(|| "the key is not valid base64".to_string())?;
    bytes
        .as_slice()
        .try_into()
        .map_err(|_| "the key must be 32 bytes".to_string())
}

fn random(len: usize) -> Result<Vec<u8>, String> {
    let mut buf = vec![0u8; len];
    getrandom::getrandom(&mut buf)
        .map_err(|e| format!("this PC could not make random bytes: {e}"))?;
    Ok(buf)
}

/// Encrypt `plain` to `public`, with fresh random bytes for the one-off key
/// and the nonce.
pub fn seal(plain: &[u8], public: &[u8; 32]) -> Result<String, String> {
    let ephemeral: [u8; 32] = random(32)?
        .as_slice()
        .try_into()
        .map_err(|_| "bad random key".to_string())?;
    let nonce: [u8; 12] = random(12)?
        .as_slice()
        .try_into()
        .map_err(|_| "bad random nonce".to_string())?;
    seal_with(plain, public, ephemeral, nonce)
}

/// The same, with the one-off key and the nonce given, so a test can repeat it.
pub fn seal_with(
    plain: &[u8],
    public: &[u8; 32],
    ephemeral: [u8; 32],
    nonce: [u8; 12],
) -> Result<String, String> {
    let shared = StaticSecret::from(ephemeral).diffie_hellman(&PublicKey::from(*public));
    let cipher = ChaCha20Poly1305::new(Key::from_slice(shared.as_bytes()));
    let data = cipher
        .encrypt(Nonce::from_slice(&nonce), plain)
        .map_err(|_| "the report details could not be encrypted".to_string())?;
    let sender = PublicKey::from(&StaticSecret::from(ephemeral)).to_bytes();
    let mut blob = Vec::with_capacity(32 + 12 + data.len());
    blob.extend_from_slice(&sender);
    blob.extend_from_slice(&nonce);
    blob.extend_from_slice(&data);
    Ok(format!("{TOKEN_PREFIX}{}", b64(&blob)))
}

/// Decrypt one token with the private key.
pub fn open(token: &str, private: &[u8; 32]) -> Result<String, String> {
    let body = token.trim();
    let body = body.strip_prefix(TOKEN_PREFIX).unwrap_or(body);
    let blob = unb64(body).ok_or_else(|| "the encrypted block is not valid base64".to_string())?;
    if blob.len() < 32 + 12 + 16 {
        return Err("the encrypted block is too short or damaged".to_string());
    }
    let sender: [u8; 32] = blob[..32]
        .try_into()
        .map_err(|_| "damaged sender key".to_string())?;
    let nonce: [u8; 12] = blob[32..44]
        .try_into()
        .map_err(|_| "damaged nonce".to_string())?;
    let data = &blob[44..];
    let shared = StaticSecret::from(*private).diffie_hellman(&PublicKey::from(sender));
    let cipher = ChaCha20Poly1305::new(Key::from_slice(shared.as_bytes()));
    let plain = cipher
        .decrypt(Nonce::from_slice(&nonce), data)
        .map_err(|_| "the block cannot be opened with this key; it may be damaged or for another key".to_string())?;
    String::from_utf8(plain).map_err(|_| "the decrypted text is not valid UTF-8".to_string())
}

/// Every `PGENC1:` token in a block of text, in order.
pub fn tokens(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let bytes = text.as_bytes();
    let mut i = 0;
    while i + TOKEN_PREFIX.len() <= bytes.len() {
        if &text[i..i + TOKEN_PREFIX.len()] == TOKEN_PREFIX {
            let start = i + TOKEN_PREFIX.len();
            let mut end = start;
            while end < bytes.len() {
                let b = bytes[end];
                if b.is_ascii_alphanumeric() || matches!(b, b'+' | b'/' | b'=' | b'-' | b'_') {
                    end += 1;
                } else {
                    break;
                }
            }
            if end > start {
                out.push(text[i..end].to_string());
                i = end;
                continue;
            }
        }
        i += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keypair() -> ([u8; 32], [u8; 32]) {
        let private = [7u8; 32];
        let public = PublicKey::from(&StaticSecret::from(private)).to_bytes();
        (private, public)
    }

    #[test]
    fn a_report_block_opens_with_the_private_key() {
        let (private, public) = keypair();
        let token = seal_with(
            b"version: 1.0\nwindows: test\n",
            &public,
            [5u8; 32],
            [1u8; 12],
        )
        .unwrap();
        assert!(token.starts_with(TOKEN_PREFIX));
        assert!(!token.contains("windows"));
        assert_eq!(open(&token, &private).unwrap(), "version: 1.0\nwindows: test\n");
    }

    #[test]
    fn another_key_cannot_open_the_block() {
        let (_, public) = keypair();
        let token = seal_with(b"secret", &public, [5u8; 32], [1u8; 12]).unwrap();
        assert!(open(&token, &[9u8; 32]).is_err());
    }

    #[test]
    fn tokens_are_found_in_issue_text() {
        let text = "hello\nPGENC1:AAAA+/==\nmore PGENC1:BBBB\n";
        let found = tokens(text);
        assert_eq!(found, vec!["PGENC1:AAAA+/==", "PGENC1:BBBB"]);
    }
}
