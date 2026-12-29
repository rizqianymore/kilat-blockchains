use std::fs;
#[cfg(unix)]
use std::io::Write;
use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chain_core::Keypair;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

pub const KEYSTORE_VERSION: u8 = 2;
const SALT_BYTES: usize = 16;
const NONCE_BYTES: usize = 12;

/// Argon2id parameters, stored in the file so existing keystores stay
/// decryptable after defaults change.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KdfParams {
    pub m_cost: u32,
    pub t_cost: u32,
    pub p_cost: u32,
}

impl Default for KdfParams {
    fn default() -> Self {
        // RFC 9106 second recommendation (memory-constrained high security):
        // 64 MiB, 3 iterations, 4 lanes. Existing keystores keep their stored params.
        Self {
            m_cost: 65_536,
            t_cost: 3,
            p_cost: 4,
        }
    }
}

#[derive(Debug, Serialize, Deserialize)]
pub struct KeystoreFile {
    #[serde(default = "default_version")]
    pub version: u8,
    pub address: String,
    pub salt_b64: String,
    pub nonce_b64: String,
    pub ciphertext_b64: String,
    #[serde(default)]
    pub kdf: KdfParams,
}

fn default_version() -> u8 {
    1
}

fn derive_key(
    password: &str,
    salt: &[u8],
    kdf: &KdfParams,
) -> Result<Zeroizing<[u8; 32]>, Box<dyn std::error::Error>> {
    let params = Params::new(kdf.m_cost, kdf.t_cost, kdf.p_cost, None)
        .map_err(|e| format!("invalid argon2 parameters: {e}"))?;
    let argon = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = Zeroizing::new([0u8; 32]);
    argon
        .hash_password_into(password.as_bytes(), salt, key.as_mut())
        .map_err(|e| format!("argon2 error: {e}"))?;
    Ok(key)
}

fn decode_exact(
    b64: &str,
    expected: usize,
    what: &str,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let bytes = BASE64.decode(b64)?;
    if bytes.len() != expected {
        return Err(format!("{what} must be {expected} bytes, got {}", bytes.len()).into());
    }
    Ok(bytes)
}

#[cfg(unix)]
fn restrict_permissions(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::PermissionsExt;
    let mut perms = fs::metadata(path)?.permissions();
    perms.set_mode(0o600);
    fs::set_permissions(path, perms)
}

#[cfg(not(unix))]
fn restrict_permissions(_path: &Path) -> std::io::Result<()> {
    Ok(())
}

pub fn save_keystore(
    path: impl AsRef<Path>,
    keypair: &Keypair,
    password: &str,
) -> Result<KeystoreFile, Box<dyn std::error::Error>> {
    let path = path.as_ref();
    let mut salt = [0u8; SALT_BYTES];
    let mut nonce_bytes = [0u8; NONCE_BYTES];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let kdf = KdfParams::default();
    let key = derive_key(password, &salt, &kdf)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())?;
    let secret = Zeroizing::new(keypair.secret_bytes());
    let address = keypair.address().to_string();

    // The address is authenticated data: swapping it in the JSON makes decryption fail.
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: secret.as_slice(),
                aad: address.as_bytes(),
            },
        )
        .map_err(|e| format!("encrypt error: {e}"))?;

    let ks = KeystoreFile {
        version: KEYSTORE_VERSION,
        address,
        salt_b64: BASE64.encode(salt),
        nonce_b64: BASE64.encode(nonce_bytes),
        ciphertext_b64: BASE64.encode(ciphertext),
        kdf,
    };

    if let Some(parent) = path.parent() {
        if !parent.as_os_str().is_empty() {
            fs::create_dir_all(parent)?;
        }
    }

    // Create the file with 0600 from the start, so the sealed key is never
    // world-readable, not even for an instant.
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(path)?;
        file.write_all(serde_json::to_string_pretty(&ks)?.as_bytes())?;
        file.sync_all()?;
    }
    #[cfg(not(unix))]
    {
        fs::write(path, serde_json::to_string_pretty(&ks)?)?;
    }
    restrict_permissions(path)?;

    Ok(ks)
}

pub fn load_keystore(
    path: impl AsRef<Path>,
    password: &str,
) -> Result<Keypair, Box<dyn std::error::Error>> {
    let raw = fs::read_to_string(path)?;
    let ks: KeystoreFile = serde_json::from_str(&raw)?;
    let salt = decode_exact(&ks.salt_b64, SALT_BYTES, "salt")?;
    let nonce_bytes = decode_exact(&ks.nonce_b64, NONCE_BYTES, "nonce")?;
    let ciphertext = BASE64.decode(&ks.ciphertext_b64)?;

    let address = chain_core::Address::from_hex(&ks.address)?;
    let key = derive_key(password, &salt, &ks.kdf)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())?;
    // Version 1 keystores were sealed without associated data; newer ones bind
    // the address into the AEAD tag.
    let plaintext = Zeroizing::new(
        if ks.version >= 2 {
            cipher.decrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: ciphertext.as_slice(),
                    aad: address.as_str().as_bytes(),
                },
            )
        } else {
            cipher.decrypt(Nonce::from_slice(&nonce_bytes), ciphertext.as_slice())
        }
        .map_err(|_| "failed to decrypt keystore (wrong password or tampered file)")?,
    );
    let secret = Zeroizing::new(
        <[u8; 32]>::try_from(plaintext.as_slice()).map_err(|_| "invalid decrypted key length")?,
    );
    let keypair = Keypair::from_secret_bytes(&secret);
    if keypair.address() != address {
        return Err("keystore address does not match the decrypted key".into());
    }
    Ok(keypair)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn scratch(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("kilat-keystore-{name}-{}.json", std::process::id()))
    }

    #[test]
    fn roundtrip_and_wrong_password() {
        let path = scratch("roundtrip");
        let kp = Keypair::generate();
        let ks = save_keystore(&path, &kp, "correct horse").unwrap();
        assert_eq!(ks.version, KEYSTORE_VERSION);

        let loaded = load_keystore(&path, "correct horse").unwrap();
        assert_eq!(loaded.address(), kp.address());
        assert!(load_keystore(&path, "wrong").is_err());

        let _ = fs::remove_file(&path);
    }

    #[test]
    fn swapped_address_is_rejected() {
        let path = scratch("aad");
        let kp = Keypair::generate();
        let mut ks = save_keystore(&path, &kp, "pw").unwrap();
        ks.address = Keypair::generate().address().to_string();
        fs::write(&path, serde_json::to_string(&ks).unwrap()).unwrap();
        assert!(load_keystore(&path, "pw").is_err());
        let _ = fs::remove_file(&path);
    }

    #[cfg(unix)]
    #[test]
    fn keystore_is_not_world_readable() {
        use std::os::unix::fs::PermissionsExt;
        let path = scratch("perms");
        let kp = Keypair::generate();
        save_keystore(&path, &kp, "pw").unwrap();
        let mode = fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        let _ = fs::remove_file(&path);
    }
}
