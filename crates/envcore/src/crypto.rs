//! Passphrase encryption for exported files: Argon2id key derivation + AES-256-GCM.

use aes_gcm::Aes256Gcm;
use aes_gcm::aead::{Aead, KeyInit};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::Engine;
use serde::{Deserialize, Serialize};

const B64: base64::engine::GeneralPurpose = base64::engine::general_purpose::STANDARD;

/// Encrypted payload with everything needed to decrypt it given the passphrase.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Sealed {
    pub kdf: String,
    pub m_cost_kib: u32,
    pub t_cost: u32,
    pub p_cost: u32,
    pub salt: String,
    pub cipher: String,
    pub nonce: String,
    pub ciphertext: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CryptoError {
    WeakPassphrase,
    WrongPassphraseOrCorrupt,
    Unsupported(String),
    Internal(String),
}

impl std::fmt::Display for CryptoError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CryptoError::WeakPassphrase => f.write_str("The passphrase must be at least 8 characters long."),
            CryptoError::WrongPassphraseOrCorrupt => {
                f.write_str("The passphrase is wrong or the file was modified; nothing was decrypted.")
            }
            CryptoError::Unsupported(s) => write!(f, "Unsupported encryption format: {s}"),
            CryptoError::Internal(s) => write!(f, "Encryption failed: {s}"),
        }
    }
}

impl std::error::Error for CryptoError {}

/// OWASP-recommended minimum Argon2id parameters (19 MiB, 2 passes, 1 lane).
const M_COST: u32 = 19 * 1024;
const T_COST: u32 = 2;
const P_COST: u32 = 1;
pub const MIN_PASSPHRASE_CHARS: usize = 8;

fn derive_key(passphrase: &str, salt: &[u8], m: u32, t: u32, p: u32) -> Result<[u8; 32], CryptoError> {
    // Reject absurd parameters from untrusted files (memory exhaustion).
    if m > 1024 * 1024 || t > 20 || p > 16 {
        return Err(CryptoError::Unsupported(
            "key-derivation parameters are out of range".into(),
        ));
    }
    let params = Params::new(m, t, p, Some(32)).map_err(|e| CryptoError::Unsupported(e.to_string()))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; 32];
    argon
        .hash_password_into(passphrase.as_bytes(), salt, &mut key)
        .map_err(|e| CryptoError::Internal(e.to_string()))?;
    Ok(key)
}

fn random<const N: usize>() -> Result<[u8; N], CryptoError> {
    let mut b = [0u8; N];
    getrandom::fill(&mut b).map_err(|e| CryptoError::Internal(e.to_string()))?;
    Ok(b)
}

/// Encrypts `plaintext` with a key derived from `passphrase`.
pub fn seal(plaintext: &[u8], passphrase: &str) -> Result<Sealed, CryptoError> {
    if passphrase.chars().count() < MIN_PASSPHRASE_CHARS {
        return Err(CryptoError::WeakPassphrase);
    }
    let salt: [u8; 16] = random()?;
    let nonce: [u8; 12] = random()?;
    let key = derive_key(passphrase, &salt, M_COST, T_COST, P_COST)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| CryptoError::Internal(e.to_string()))?;
    let nonce_arr =
        aes_gcm::Nonce::try_from(&nonce[..]).map_err(|_| CryptoError::Internal("nonce".into()))?;
    let ct = cipher
        .encrypt(&nonce_arr, plaintext)
        .map_err(|e| CryptoError::Internal(e.to_string()))?;
    Ok(Sealed {
        kdf: "argon2id".into(),
        m_cost_kib: M_COST,
        t_cost: T_COST,
        p_cost: P_COST,
        salt: B64.encode(salt),
        cipher: "aes-256-gcm".into(),
        nonce: B64.encode(nonce),
        ciphertext: B64.encode(ct),
    })
}

/// Decrypts a [`Sealed`] payload.
pub fn open(sealed: &Sealed, passphrase: &str) -> Result<Vec<u8>, CryptoError> {
    if sealed.kdf != "argon2id" || sealed.cipher != "aes-256-gcm" {
        return Err(CryptoError::Unsupported(format!(
            "{}/{}",
            sealed.kdf, sealed.cipher
        )));
    }
    let bad = |_| CryptoError::WrongPassphraseOrCorrupt;
    let salt = B64.decode(&sealed.salt).map_err(bad)?;
    let nonce = B64.decode(&sealed.nonce).map_err(bad)?;
    let ct = B64.decode(&sealed.ciphertext).map_err(bad)?;
    if nonce.len() != 12 || salt.len() < 8 {
        return Err(CryptoError::WrongPassphraseOrCorrupt);
    }
    let key = derive_key(passphrase, &salt, sealed.m_cost_kib, sealed.t_cost, sealed.p_cost)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|e| CryptoError::Internal(e.to_string()))?;
    let nonce_arr =
        aes_gcm::Nonce::try_from(&nonce[..]).map_err(|_| CryptoError::WrongPassphraseOrCorrupt)?;
    cipher
        .decrypt(&nonce_arr, ct.as_ref())
        .map_err(|_| CryptoError::WrongPassphraseOrCorrupt)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_and_wrong_passphrase() {
        let s = seal(b"{\"TOKEN\":\"secret\"}", "correct horse").unwrap();
        assert!(!s.ciphertext.contains("secret"));
        assert_eq!(open(&s, "correct horse").unwrap(), b"{\"TOKEN\":\"secret\"}");
        assert_eq!(
            open(&s, "wrong horse!").unwrap_err(),
            CryptoError::WrongPassphraseOrCorrupt
        );
        let mut tampered = s.clone();
        tampered.ciphertext = B64.encode(b"0123456789abcdef0123456789");
        assert_eq!(
            open(&tampered, "correct horse").unwrap_err(),
            CryptoError::WrongPassphraseOrCorrupt
        );
        assert_eq!(seal(b"x", "short").unwrap_err(), CryptoError::WeakPassphrase);
        let s2 = seal(b"x", "correct horse").unwrap();
        assert_ne!(s.salt, s2.salt, "random salt per file");
    }

    #[test]
    fn hostile_parameters_are_rejected() {
        let mut s = seal(b"x", "correct horse").unwrap();
        s.m_cost_kib = u32::MAX;
        assert!(matches!(
            open(&s, "correct horse"),
            Err(CryptoError::Unsupported(_))
        ));
    }
}
