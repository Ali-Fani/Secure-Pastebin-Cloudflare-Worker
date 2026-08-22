use crate::models::{ArtifactFile, EncryptedArtifact};
use aes_gcm::{
    aead::{generic_array::GenericArray, AeadInPlace, KeyInit},
    Aes256Gcm, Nonce,
};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use chrono::Utc;
use rand::Rng;
use scrypt::{scrypt, Params};
use serde_json::json;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use thiserror::Error;
use zeroize::Zeroize;

#[derive(Debug, Error)]
pub enum CryptoError {
    #[error("backup passphrase is empty")]
    EmptyPassphrase,
    #[error("key derivation failed: {0}")]
    Kdf(String),
    #[error("encryption failed")]
    Encrypt,
    #[error("decryption failed: wrong passphrase or damaged artifact")]
    Decrypt,
    #[error("artifact file error: {0}")]
    Io(#[from] std::io::Error),
    #[error("artifact JSON error: {0}")]
    Json(#[from] serde_json::Error),
}

const FORMAT: &str = "vaultnest";
const VERSION: u32 = 1;
const ALGORITHM: &str = "aes-256-gcm";
const KDF: &str = "scrypt";
const LOG_N: u8 = 15;
const R: u32 = 8;
const P: u32 = 1;

pub fn encrypt_to_file(
    vault_json: &[u8],
    passphrase: &str,
    path: &Path,
) -> Result<ArtifactFile, CryptoError> {
    if passphrase.trim().is_empty() {
        return Err(CryptoError::EmptyPassphrase);
    }
    let created_at = Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true);
    let aad_value = json!({ "format": FORMAT, "version": VERSION, "algorithm": ALGORITHM, "createdAt": created_at });
    let aad = serde_json::to_vec(&aad_value)?;
    let mut salt = [0u8; 16];
    rand::rng().fill(&mut salt);
    let mut iv = [0u8; 12];
    rand::rng().fill(&mut iv);
    let mut key = derive_key(passphrase.as_bytes(), &salt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| CryptoError::Encrypt)?;
    let mut ciphertext = vault_json.to_vec();
    let tag = cipher
        .encrypt_in_place_detached(Nonce::from_slice(&iv), &aad, &mut ciphertext)
        .map_err(|_| CryptoError::Encrypt)?;
    key.zeroize();

    let mut kdf_params = HashMap::new();
    kdf_params.insert("N".into(), 1u32 << LOG_N);
    kdf_params.insert("r".into(), R);
    kdf_params.insert("p".into(), P);
    let artifact = EncryptedArtifact {
        format: FORMAT.into(),
        version: VERSION,
        algorithm: ALGORITHM.into(),
        kdf: KDF.into(),
        kdf_params,
        salt: B64.encode(salt),
        iv: B64.encode(iv),
        aad: B64.encode(&aad),
        ciphertext: B64.encode(&ciphertext),
        tag: B64.encode(tag),
        created_at,
        source: "bitwarden-cli-json".into(),
    };
    let bytes = serde_json::to_vec_pretty(&artifact)?;
    fs::write(path, &bytes)?;
    let checksum = hex::encode(Sha256::digest(&bytes));
    Ok(ArtifactFile {
        name: path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        path: path.to_path_buf(),
        bytes: bytes.len() as u64,
        checksum,
    })
}

pub fn decrypt_from_file(path: &Path, passphrase: &str) -> Result<Vec<u8>, CryptoError> {
    if passphrase.trim().is_empty() {
        return Err(CryptoError::EmptyPassphrase);
    }
    let artifact: EncryptedArtifact = serde_json::from_slice(&fs::read(path)?)?;
    if artifact.format != FORMAT
        || artifact.version != VERSION
        || artifact.algorithm != ALGORITHM
        || artifact.kdf != KDF
    {
        return Err(CryptoError::Decrypt);
    }
    let salt = B64
        .decode(artifact.salt)
        .map_err(|_| CryptoError::Decrypt)?;
    let iv = B64.decode(artifact.iv).map_err(|_| CryptoError::Decrypt)?;
    let aad = B64.decode(artifact.aad).map_err(|_| CryptoError::Decrypt)?;
    let tag = B64.decode(artifact.tag).map_err(|_| CryptoError::Decrypt)?;
    let mut ciphertext = B64
        .decode(artifact.ciphertext)
        .map_err(|_| CryptoError::Decrypt)?;
    let mut key = derive_key(passphrase.as_bytes(), &salt).map_err(|_| CryptoError::Decrypt)?;
    let cipher = Aes256Gcm::new_from_slice(&key).map_err(|_| CryptoError::Decrypt)?;
    let result = cipher.decrypt_in_place_detached(
        Nonce::from_slice(&iv),
        &aad,
        &mut ciphertext,
        GenericArray::from_slice(&tag),
    );
    key.zeroize();
    result.map_err(|_| CryptoError::Decrypt)?;
    Ok(ciphertext)
}

fn derive_key(passphrase: &[u8], salt: &[u8]) -> Result<[u8; 32], CryptoError> {
    let params = Params::new(LOG_N, R, P, 32).map_err(|e| CryptoError::Kdf(e.to_string()))?;
    let mut key = [0u8; 32];
    scrypt(passphrase, salt, &params, &mut key).map_err(|e| CryptoError::Kdf(e.to_string()))?;
    Ok(key)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn round_trip_is_authenticated() {
        let dir = std::env::temp_dir();
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = dir.join(format!("vaultnest-test-{stamp}.vaultnest"));
        let input = br#"{"items":[{"name":"example","login":{"password":"secret"}}]}"#;
        let artifact = encrypt_to_file(input, "correct horse battery staple", &path).unwrap();
        assert_eq!(artifact.bytes, fs::metadata(&path).unwrap().len());
        assert_eq!(
            decrypt_from_file(&path, "correct horse battery staple").unwrap(),
            input
        );
        assert!(decrypt_from_file(&path, "wrong").is_err());
        let _ = fs::remove_file(path);
    }
}
