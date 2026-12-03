use nex_sec::{open_chunk, seal_chunk, EncryptedChunk};
use std::collections::HashMap;
use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};

/// Uniform trait for pluggable encrypted storage backends (Local NVMe, S3, Hugging Face).
pub trait StorageBackend {
    fn put_chunk(&mut self, key: &[u8; 32], nonce: [u8; 24], data: &[u8]) -> io::Result<[u8; 32]>;
    fn get_chunk(&self, key: &[u8; 32], content_hash: &[u8; 32]) -> io::Result<Option<Vec<u8>>>;
}

/// Atomic WAL-backed local content-addressed store.
pub struct LocalCasStore {
    root: PathBuf,
    index: HashMap<[u8; 32], EncryptedChunk>,
}

impl LocalCasStore {
    pub fn open(root: impl AsRef<Path>) -> io::Result<Self> {
        let root = root.as_ref().to_path_buf();
        fs::create_dir_all(&root)?;
        Ok(Self {
            root,
            index: HashMap::new(),
        })
    }

    fn write_wal_entry(&self, hash_hex: &str, bytes: &[u8]) -> io::Result<()> {
        let tmp_path = self.root.join(format!("{hash_hex}.wal.tmp"));
        let final_path = self.root.join(format!("{hash_hex}.chunk"));
        {
            let mut f = fs::File::create(&tmp_path)?;
            f.write_all(bytes)?;
            f.sync_all()?;
        }
        fs::rename(tmp_path, final_path)
    }
}

impl StorageBackend for LocalCasStore {
    fn put_chunk(&mut self, key: &[u8; 32], nonce: [u8; 24], data: &[u8]) -> io::Result<[u8; 32]> {
        let chunk = seal_chunk(key, nonce, data);
        let hash = chunk.content_hash;
        let hex: String = hash.iter().map(|b| format!("{b:02x}")).collect();
        self.write_wal_entry(&hex, &chunk.ciphertext)?;
        self.index.insert(hash, chunk);
        Ok(hash)
    }

    fn get_chunk(&self, key: &[u8; 32], content_hash: &[u8; 32]) -> io::Result<Option<Vec<u8>>> {
        Ok(self
            .index
            .get(content_hash)
            .and_then(|chunk| open_chunk(key, chunk)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wal_store_puts_and_verifies_encrypted_chunks() {
        let dir = std::env::temp_dir().join("nex_store_test");
        let _ = fs::remove_dir_all(&dir);
        let mut store = LocalCasStore::open(&dir).expect("open store");
        let key = [5u8; 32];
        let hash = store
            .put_chunk(&key, [1u8; 24], b"model-weights-v1")
            .expect("put chunk");
        let loaded = store.get_chunk(&key, &hash).expect("get chunk");
        assert_eq!(loaded.as_deref(), Some(&b"model-weights-v1"[..]));
        let _ = fs::remove_dir_all(&dir);
    }
}
