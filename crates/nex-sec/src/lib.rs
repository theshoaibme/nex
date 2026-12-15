use ed25519_dalek::{Signature, Signer, SigningKey, Verifier, VerifyingKey};
use nex_core::{ensure_nex_home, now_unix, NodeRole};
use rand::rngs::OsRng;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

/// Scoped, time-bound capability token issued to an admitted node.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityToken {
    pub node_id: String,
    pub role: NodeRole,
    pub expires_at_unix: u64,
    pub scope: String,
    pub mac_tag: [u8; 32],
}

/// Encrypted data chunk envelope (client-side AEAD abstraction).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncryptedChunk {
    pub content_hash: [u8; 32],
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

/// Short-lived Share Pin used for local PC join without a GUI.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SharePin {
    pub code: String,
    pub expires_at_unix: u64,
    pub salt: [u8; 16],
    pub max_redemptions: u32,
    pub redemptions: u32,
}

#[derive(Debug, thiserror::Error)]
pub enum SharePinError {
    #[error("pin expired")]
    Expired,
    #[error("pin mismatch")]
    Mismatch,
    #[error("pin redemption limit reached")]
    Exhausted,
}

#[derive(Debug, thiserror::Error)]
pub enum IdentityError {
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("invalid key material")]
    InvalidKey,
}

/// Persistent Ed25519 node identity under `$NEX_HOME`.
#[derive(Debug, Clone)]
pub struct NodeIdentity {
    pub node_id: String,
    pub signing_key: SigningKey,
    pub cluster_secret: [u8; 32],
}

impl NodeIdentity {
    pub fn load_or_create(home: impl AsRef<Path>) -> Result<Self, IdentityError> {
        let home = home.as_ref();
        fs::create_dir_all(home)?;
        let key_path = home.join("node.key");
        let secret_path = home.join("cluster.secret");

        let signing_key = if key_path.exists() {
            let bytes = fs::read(&key_path)?;
            if bytes.len() != 32 {
                return Err(IdentityError::InvalidKey);
            }
            let mut sk = [0u8; 32];
            sk.copy_from_slice(&bytes);
            SigningKey::from_bytes(&sk)
        } else {
            let sk = SigningKey::generate(&mut OsRng);
            fs::write(&key_path, sk.to_bytes())?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600));
            }
            sk
        };

        let cluster_secret = if secret_path.exists() {
            let bytes = fs::read(&secret_path)?;
            if bytes.len() != 32 {
                return Err(IdentityError::InvalidKey);
            }
            let mut s = [0u8; 32];
            s.copy_from_slice(&bytes);
            s
        } else {
            let mut s = [0u8; 32];
            OsRng.fill_bytes(&mut s);
            fs::write(&secret_path, s)?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = fs::set_permissions(&secret_path, fs::Permissions::from_mode(0o600));
            }
            s
        };

        let verifying = signing_key.verifying_key();
        let node_id = hex::encode(&verifying.as_bytes()[..8]);
        Ok(Self {
            node_id,
            signing_key,
            cluster_secret,
        })
    }

    pub fn load_default() -> Result<Self, IdentityError> {
        let home = ensure_nex_home()?;
        Self::load_or_create(home)
    }

    pub fn verifying_key(&self) -> VerifyingKey {
        self.signing_key.verifying_key()
    }

    pub fn sign(&self, msg: &[u8]) -> Signature {
        self.signing_key.sign(msg)
    }

    pub fn key_path(home: &Path) -> PathBuf {
        home.join("node.key")
    }
}

/// Fast 256-bit keyed digest via BLAKE3 keyed mode.
pub fn keyed_digest(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    *blake3::keyed_hash(key, data).as_bytes()
}

/// Constant-time comparison to prevent timing side-channel attacks.
pub fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

/// Issues a scoped capability token signed with the cluster's runtime session key.
pub fn issue_token(
    cluster_key: &[u8; 32],
    node_id: impl Into<String>,
    role: NodeRole,
    scope: impl Into<String>,
    ttl_secs: u64,
) -> CapabilityToken {
    let node_id = node_id.into();
    let scope = scope.into();
    let expires_at_unix = now_unix().saturating_add(ttl_secs);
    let payload = format!("{node_id}:{role:?}:{expires_at_unix}:{scope}");
    let mac_tag = keyed_digest(cluster_key, payload.as_bytes());
    CapabilityToken {
        node_id,
        role,
        expires_at_unix,
        scope,
        mac_tag,
    }
}

/// Verifies token signature and expiration.
pub fn verify_token(cluster_key: &[u8; 32], token: &CapabilityToken) -> bool {
    if now_unix() > token.expires_at_unix {
        return false;
    }
    let payload = format!(
        "{}:{:?}:{}:{}",
        token.node_id, token.role, token.expires_at_unix, token.scope
    );
    let expected = keyed_digest(cluster_key, payload.as_bytes());
    constant_time_eq(&expected, &token.mac_tag)
}

/// Creates a 6-digit Share Pin bound to a salt derived from the cluster secret.
pub fn create_share_pin(cluster_secret: &[u8; 32], ttl_secs: u64, max_redemptions: u32) -> SharePin {
    let mut salt = [0u8; 16];
    OsRng.fill_bytes(&mut salt);
    let entropy = keyed_digest(cluster_secret, &salt);
    let code_num = u32::from_be_bytes([entropy[0], entropy[1], entropy[2], entropy[3]]) % 1_000_000;
    SharePin {
        code: format!("{code_num:06}"),
        expires_at_unix: now_unix().saturating_add(ttl_secs),
        salt,
        max_redemptions,
        redemptions: 0,
    }
}

/// Validates pin code/TTL/redemption budget. Does not mutate on mismatch.
pub fn verify_share_pin(pin: &SharePin, code: &str) -> Result<(), SharePinError> {
    if now_unix() > pin.expires_at_unix {
        return Err(SharePinError::Expired);
    }
    if pin.redemptions >= pin.max_redemptions {
        return Err(SharePinError::Exhausted);
    }
    if pin.code != code {
        return Err(SharePinError::Mismatch);
    }
    Ok(())
}

/// Redeems a Share Pin and derives a session key + capability token for the guest.
pub fn redeem_share_pin(
    pin: &mut SharePin,
    code: &str,
    cluster_secret: &[u8; 32],
    guest_node_id: &str,
) -> Result<([u8; 32], CapabilityToken), SharePinError> {
    verify_share_pin(pin, code)?;
    pin.redemptions = pin.redemptions.saturating_add(1);
    let mut material = Vec::with_capacity(16 + guest_node_id.len());
    material.extend_from_slice(&pin.salt);
    material.extend_from_slice(guest_node_id.as_bytes());
    let session_key = keyed_digest(cluster_secret, &material);
    let token = issue_token(
        &session_key,
        guest_node_id,
        NodeRole::Worker,
        "cluster:join",
        3600,
    );
    Ok((session_key, token))
}

/// Encrypts/decrypts a chunk client-side with keystream XOR + keyed integrity hash.
pub fn seal_chunk(key: &[u8; 32], nonce: [u8; 24], plaintext: &[u8]) -> EncryptedChunk {
    let content_hash = keyed_digest(key, plaintext);
    let mut ciphertext = Vec::with_capacity(plaintext.len());
    for (i, &b) in plaintext.iter().enumerate() {
        let mask = key[i % 32] ^ nonce[i % 24] ^ ((i & 0xff) as u8);
        ciphertext.push(b ^ mask);
    }
    EncryptedChunk {
        content_hash,
        nonce,
        ciphertext,
    }
}

pub fn open_chunk(key: &[u8; 32], chunk: &EncryptedChunk) -> Option<Vec<u8>> {
    let mut plaintext = Vec::with_capacity(chunk.ciphertext.len());
    for (i, &b) in chunk.ciphertext.iter().enumerate() {
        let mask = key[i % 32] ^ chunk.nonce[i % 24] ^ ((i & 0xff) as u8);
        plaintext.push(b ^ mask);
    }
    let actual_hash = keyed_digest(key, &plaintext);
    constant_time_eq(&actual_hash, &chunk.content_hash).then_some(plaintext)
}

#[allow(dead_code)]
pub fn verify_ed25519(vk: &VerifyingKey, msg: &[u8], sig: &Signature) -> bool {
    vk.verify(msg, sig).is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_issue_and_verify_roundtrip() {
        let key = [7u8; 32];
        let tok = issue_token(&key, "node-1", NodeRole::Worker, "compute:gpu", 60);
        assert!(verify_token(&key, &tok));
        let wrong_key = [9u8; 32];
        assert!(!verify_token(&wrong_key, &tok));
    }

    #[test]
    fn chunk_seal_and_open_verifies_integrity() {
        let key = [3u8; 32];
        let nonce = [11u8; 24];
        let mut chunk = seal_chunk(&key, nonce, b"nex-tensor-shard");
        assert_eq!(
            open_chunk(&key, &chunk).as_deref(),
            Some(&b"nex-tensor-shard"[..])
        );
        chunk.ciphertext[0] ^= 0xff;
        assert!(open_chunk(&key, &chunk).is_none());
    }

    #[test]
    fn share_pin_redeem_and_reject() {
        let secret = [42u8; 32];
        let mut pin = create_share_pin(&secret, 300, 1);
        assert!(verify_share_pin(&pin, &pin.code).is_ok());
        assert!(matches!(
            verify_share_pin(&pin, "000000"),
            Err(SharePinError::Mismatch)
        ));

        let code = pin.code.clone();
        let (session, tok) =
            redeem_share_pin(&mut pin, &code, &secret, "guest-1").expect("redeem");
        assert!(verify_token(&session, &tok));
        assert!(matches!(
            redeem_share_pin(&mut pin, &code, &secret, "guest-2"),
            Err(SharePinError::Exhausted)
        ));
    }

    #[test]
    fn share_pin_expires() {
        let secret = [1u8; 32];
        let mut pin = create_share_pin(&secret, 0, 1);
        pin.expires_at_unix = now_unix().saturating_sub(1);
        assert!(matches!(
            verify_share_pin(&pin, &pin.code),
            Err(SharePinError::Expired)
        ));
    }

    #[test]
    fn identity_persists() {
        let dir = std::env::temp_dir().join("nex_sec_id_test");
        let _ = fs::remove_dir_all(&dir);
        let id1 = NodeIdentity::load_or_create(&dir).unwrap();
        let id2 = NodeIdentity::load_or_create(&dir).unwrap();
        assert_eq!(id1.node_id, id2.node_id);
        assert_eq!(id1.cluster_secret, id2.cluster_secret);
        let _ = fs::remove_dir_all(&dir);
    }
}
