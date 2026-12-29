use std::fs;
#[cfg(unix)]
use std::io::Write;
use std::path::Path;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use base64::engine::general_purpose::STANDARD as BASE64;
use base64::Engine;
use chain_core::pq::PqKeypair;
use chain_core::{Address, Keypair};
use rand::RngCore;
use serde::{Deserialize, Serialize};
use zeroize::Zeroizing;

/// Classic Ed25519-only keystore.
pub const KEYSTORE_VERSION: u8 = 2;
/// Hybrid keystore that also carries a Dilithium3 secret key.
pub const PQ_KEYSTORE_VERSION: u8 = 3;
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

/// Version 3 plaintext payload: one Ed25519 seed plus an optional Dilithium3
/// keypair. Kept inside the AEAD so neither half leaks on its own.
#[derive(Serialize, Deserialize)]
struct PayloadV3 {
    ed25519_secret_hex: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dilithium_public_key_hex: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    dilithium_secret_hex: Option<String>,
}

pub struct LoadedKeystore {
    pub address: Address,
    pub keypair: Keypair,
    pub pq: Option<PqKeypair>,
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

fn seal(
    path: &Path,
    version: u8,
    keypair: &Keypair,
    pq: Option<&PqKeypair>,
    password: &str,
) -> Result<KeystoreFile, Box<dyn std::error::Error>> {
    let mut salt = [0u8; SALT_BYTES];
    let mut nonce_bytes = [0u8; NONCE_BYTES];
    rand::thread_rng().fill_bytes(&mut salt);
    rand::thread_rng().fill_bytes(&mut nonce_bytes);

    let kdf = KdfParams::default();
    let key = derive_key(password, &salt, &kdf)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())?;
    let address = keypair.address().to_string();

    let plaintext = Zeroizing::new(if version >= PQ_KEYSTORE_VERSION {
        let payload = PayloadV3 {
            ed25519_secret_hex: hex::encode(keypair.secret_bytes()),
            dilithium_public_key_hex: pq.map(|p| hex::encode(p.public_key_bytes())),
            dilithium_secret_hex: pq.map(|p| hex::encode(p.secret_key_bytes())),
        };
        serde_json::to_vec(&payload)?
    } else {
        keypair.secret_bytes().to_vec()
    });

    // The address is authenticated data: swapping it in the JSON makes decryption fail.
    let ciphertext = cipher
        .encrypt(
            Nonce::from_slice(&nonce_bytes),
            Payload {
                msg: plaintext.as_slice(),
                aad: address.as_bytes(),
            },
        )
        .map_err(|e| format!("encrypt error: {e}"))?;

    let ks = KeystoreFile {
        version,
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

pub fn save_keystore(
    path: impl AsRef<Path>,
    keypair: &Keypair,
    password: &str,
) -> Result<KeystoreFile, Box<dyn std::error::Error>> {
    seal(path.as_ref(), KEYSTORE_VERSION, keypair, None, password)
}

pub fn save_pq_keystore(
    path: impl AsRef<Path>,
    keypair: &Keypair,
    pq: &PqKeypair,
    password: &str,
) -> Result<KeystoreFile, Box<dyn std::error::Error>> {
    seal(
        path.as_ref(),
        PQ_KEYSTORE_VERSION,
        keypair,
        Some(pq),
        password,
    )
}

pub fn load_keystore(
    path: impl AsRef<Path>,
    password: &str,
) -> Result<Keypair, Box<dyn std::error::Error>> {
    Ok(load_keystore_full(path, password)?.keypair)
}

/// Loads a keystore of any version and returns the Ed25519 key plus the
/// optional post-quantum key. Version 2 files that were sealed with the legacy
/// `klt0` address are still decryptable: the raw stored address is tried as
/// associated data when the canonical Bech32m form does not authenticate.
pub fn load_keystore_full(
    path: impl AsRef<Path>,
    password: &str,
) -> Result<LoadedKeystore, Box<dyn std::error::Error>> {
    let raw = fs::read_to_string(path)?;
    let ks: KeystoreFile = serde_json::from_str(&raw)?;
    let salt = decode_exact(&ks.salt_b64, SALT_BYTES, "salt")?;
    let nonce_bytes = decode_exact(&ks.nonce_b64, NONCE_BYTES, "nonce")?;
    let ciphertext = BASE64.decode(&ks.ciphertext_b64)?;

    let address = Address::from_hex(&ks.address)?;
    let key = derive_key(password, &salt, &ks.kdf)?;
    let cipher = Aes256Gcm::new_from_slice(key.as_ref())?;

    let plaintext = Zeroizing::new(decrypt_payload(
        &ks,
        &cipher,
        &nonce_bytes,
        &ciphertext,
        &address,
    )?);

    let (keypair, pq) = if ks.version >= PQ_KEYSTORE_VERSION {
        let payload: PayloadV3 = serde_json::from_slice(plaintext.as_slice())
            .map_err(|_| "invalid version 3 keystore payload")?;
        let ed_bytes = hex::decode(payload.ed25519_secret_hex.trim())
            .map_err(|_| "invalid ed25519 secret in keystore")?;
        let ed_secret: [u8; 32] = ed_bytes
            .try_into()
            .map_err(|_| "ed25519 secret must be 32 bytes")?;
        let keypair = Keypair::from_secret_bytes(&ed_secret);
        let pq = match (
            payload.dilithium_public_key_hex,
            payload.dilithium_secret_hex,
        ) {
            (Some(pk_hex), Some(sk_hex)) => {
                let pk = hex::decode(pk_hex.trim())?;
                let sk = hex::decode(sk_hex.trim())?;
                Some(PqKeypair::from_bytes(&pk, &sk)?)
            }
            _ => None,
        };
        (keypair, pq)
    } else {
        let secret: [u8; 32] = plaintext
            .as_slice()
            .try_into()
            .map_err(|_| "invalid decrypted key length")?;
        (Keypair::from_secret_bytes(&secret), None)
    };

    if keypair.address() != address {
        return Err("keystore address does not match the decrypted key".into());
    }

    Ok(LoadedKeystore {
        address,
        keypair,
        pq,
    })
}

fn decrypt_payload(
    ks: &KeystoreFile,
    cipher: &Aes256Gcm,
    nonce: &[u8],
    ciphertext: &[u8],
    address: &Address,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let nonce = Nonce::from_slice(nonce);
    if ks.version < 2 {
        // Version 1 keystores were sealed without associated data.
        return cipher
            .decrypt(nonce, ciphertext)
            .map_err(|_| "failed to decrypt keystore (wrong password or tampered file)".into());
    }

    let canonical = address.as_str();
    let stored = ks.address.trim();
    let mut candidates: Vec<&[u8]> = vec![canonical.as_bytes()];
    if stored != canonical {
        candidates.push(stored.as_bytes());
    }
    for aad in candidates {
        let attempt = cipher.decrypt(
            nonce,
            Payload {
                msg: ciphertext,
                aad,
            },
        );
        if let Ok(plaintext) = attempt {
            return Ok(plaintext);
        }
    }
    Err("failed to decrypt keystore (wrong password or tampered file)".into())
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
    fn pq_keystore_roundtrips_both_keys() {
        let path = scratch("pq");
        let kp = Keypair::generate();
        let pq = PqKeypair::generate();
        let expected_pk = pq.public_key_bytes().to_vec();
        let ks = save_pq_keystore(&path, &kp, &pq, "pw").unwrap();
        assert_eq!(ks.version, PQ_KEYSTORE_VERSION);
        assert!(ks.address.starts_with("klt1"));

        let loaded = load_keystore_full(&path, "pw").unwrap();
        assert_eq!(loaded.keypair.address(), kp.address());
        let loaded_pq = loaded.pq.unwrap();
        assert_eq!(loaded_pq.public_key_bytes(), expected_pk.as_slice());

        // The classical loader ignores the PQ half but still works.
        assert_eq!(load_keystore(&path, "pw").unwrap().address(), kp.address());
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

    #[test]
    fn legacy_klt0_associated_data_still_decrypts() {
        let path = scratch("legacy-aad");
        let kp = Keypair::generate();
        let password = "pw";
        let mut salt = [0u8; SALT_BYTES];
        let mut nonce_bytes = [0u8; NONCE_BYTES];
        rand::thread_rng().fill_bytes(&mut salt);
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let kdf = KdfParams::default();
        let key = derive_key(password, &salt, &kdf).unwrap();
        let cipher = Aes256Gcm::new_from_slice(key.as_ref()).unwrap();
        let legacy_address = format!("klt0{}", hex::encode(kp.public_key_bytes()));
        let secret = kp.secret_bytes();
        let ciphertext = cipher
            .encrypt(
                Nonce::from_slice(&nonce_bytes),
                Payload {
                    msg: &secret,
                    aad: legacy_address.as_bytes(),
                },
            )
            .unwrap();
        let ks = KeystoreFile {
            version: 2,
            address: legacy_address,
            salt_b64: BASE64.encode(salt),
            nonce_b64: BASE64.encode(nonce_bytes),
            ciphertext_b64: BASE64.encode(ciphertext),
            kdf,
        };
        fs::write(&path, serde_json::to_string(&ks).unwrap()).unwrap();

        let loaded = load_keystore_full(&path, password).unwrap();
        assert_eq!(loaded.keypair.address(), kp.address());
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
