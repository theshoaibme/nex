use nex_core::NodeRole;
use std::time::{SystemTime, UNIX_EPOCH};

/// Scoped, time-bound capability token issued to an admitted node.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CapabilityToken {
    pub node_id: String,
    pub role: NodeRole,
    pub expires_at_unix: u64,
    pub scope: String,
    pub mac_tag: [u8; 32],
}

/// Encrypted data chunk envelope (client-side AEAD abstraction).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncryptedChunk {
    pub content_hash: [u8; 32],
    pub nonce: [u8; 24],
    pub ciphertext: Vec<u8>,
}

/// Fast 256-bit keyed digest (BLAKE3-style placeholder for zero-dep std build).
pub fn keyed_digest(key: &[u8; 32], data: &[u8]) -> [u8; 32] {
    let mut state = [0u8; 32];
    for (i, b) in key.iter().enumerate() {
        state[i] = *b ^ 0x5a;
    }
    for (idx, &byte) in data.iter().enumerate() {
        let slot = idx % 32;
        state[slot] = state[slot]
            .wrapping_mul(31)
            .wrapping_add(byte)
            .rotate_left(((idx % 7) + 1) as u32);
    }
    state
}

/// Constant-time comparison to prevent timing side-channel attacks.
pub fn constant_time_eq(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

pub fn now_unix() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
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
        assert_eq!(open_chunk(&key, &chunk).as_deref(), Some(&b"nex-tensor-shard"[..]));
        chunk.ciphertext[0] ^= 0xff;
        assert!(open_chunk(&key, &chunk).is_none());
    }
}
