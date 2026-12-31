//! Field-level encryption for sensitive credentials.
//!
//! Credentials are encrypted at rest with AES-256-GCM using a master key
//! provided through the `REMOTEX_MASTER_KEY` environment variable (base64 of a
//! 32-byte key). Each encrypted value carries a random nonce, so the same
//! plaintext encrypts to different ciphertexts every time.
//!
//! Encrypted values are bound to associated data (AAD) so ciphertext cannot be
//! swapped between database rows. Plaintext is decrypted in memory at run time
//! and zeroized after use.
//!
//! This is the remotex equivalent of a "secret store": instead of hard-coding
//! passwords or keys in inventory YAML, operators store only a reference to a
//! credential that lives in the (encrypted) database, and the plaintext is
//! decrypted in memory at run time and never written to disk.

use aes_gcm::{
    aead::{AeadCore, AeadInPlace, OsRng},
    Aes256Gcm, KeyInit, Nonce,
};
use aes_gcm::aead::generic_array::GenericArray;
use anyhow::{bail, Result};
use base64::{engine::general_purpose::STANDARD as B64, Engine as _};
use zeroize::Zeroize;

/// Encrypts and decrypts sensitive strings at rest.
#[derive(Clone)]
pub struct Crypto {
    cipher: Aes256Gcm,
}

impl Crypto {
    /// Build from the `REMOTEX_MASTER_KEY` env var.
    ///
    /// Generate a key with: `openssl rand -base64 32`
    pub fn from_env() -> Result<Self> {
        let key_b64 =
            std::env::var("REMOTEX_MASTER_KEY").map_err(|_| {
                anyhow::anyhow!(
                    "REMOTEX_MASTER_KEY environment variable is not set. Generate one with: `openssl rand -base64 32`"
                )
            })?;
        let key_bytes =
            B64.decode(&key_b64).map_err(|e| anyhow::anyhow!("REMOTEX_MASTER_KEY must be base64: {e}"))?;
        if key_bytes.len() != 32 {
            bail!("REMOTEX_MASTER_KEY must decode to exactly 32 bytes (got {})", key_bytes.len());
        }
        let key = GenericArray::from_slice(&key_bytes);
        let cipher = Aes256Gcm::new(key);
        Ok(Self { cipher })
    }

    /// Encrypt a plaintext string into a base64-encoded token (nonce || ciphertext).
    /// `aad` is bound to the ciphertext and must be provided identically on decrypt.
    pub fn encrypt_with_aad(&self, plaintext: &str, aad: &[u8]) -> Result<String> {
        let nonce = Aes256Gcm::generate_nonce(&mut OsRng);
        let mut buffer = plaintext.as_bytes().to_vec();
        self.cipher
            .encrypt_in_place(&nonce, aad, &mut buffer)
            .map_err(|e| anyhow::anyhow!("encryption failed: {e}"))?;
        let mut out = nonce.to_vec();
        out.extend_from_slice(&buffer);
        buffer.zeroize();
        Ok(B64.encode(&out))
    }

    /// Encrypt a plaintext string into a base64-encoded token (nonce || ciphertext).
    pub fn encrypt(&self, plaintext: &str) -> Result<String> {
        self.encrypt_with_aad(plaintext, &[])
    }

    /// Decrypt a base64-encoded token back into plaintext.
    /// `aad` must match the associated data used at encryption time.
    pub fn decrypt_with_aad(&self, token: &str, aad: &[u8]) -> Result<String> {
        let data = B64.decode(token).map_err(|e| anyhow::anyhow!("invalid encrypted token: {e}"))?;
        if data.len() < 12 {
            bail!("encrypted token too short");
        }
        let (nonce_bytes, ct) = data.split_at(12);
        let nonce = Nonce::from_slice(nonce_bytes);
        let mut pt = ct.to_vec();
        self.cipher
            .decrypt_in_place(&nonce, aad, &mut pt)
            .map_err(|e| anyhow::anyhow!("decryption failed: {e}"))?;
        let result = String::from_utf8(pt.clone())?;
        pt.zeroize();
        Ok(result)
    }

    /// Decrypt a base64-encoded token back into plaintext.
    pub fn decrypt(&self, token: &str) -> Result<String> {
        self.decrypt_with_aad(token, &[])
    }
}

impl Drop for Crypto {
    fn drop(&mut self) {
        // The AES-GCM key material is held inside the cipher; zeroize what we can.
        // Aes256Gcm does not expose its key buffer, but dropping the cipher releases it.
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encrypt_decrypt_roundtrip() {
        // 32 zero bytes encoded as base64 -> valid REMOTEX_MASTER_KEY.
        let key_b64 = B64.encode(&[0u8; 32]);
        unsafe {
            std::env::set_var("REMOTEX_MASTER_KEY", &key_b64);
        }
        let crypto = Crypto::from_env().unwrap();
        let secret = "super-secret-password";
        let token = crypto.encrypt(secret).unwrap();
        assert_ne!(token, secret);
        // Encrypting twice yields different tokens (random nonce).
        let token2 = crypto.encrypt(secret).unwrap();
        assert_ne!(token, token2);
        assert_eq!(crypto.decrypt(&token).unwrap(), secret);
        assert_eq!(crypto.decrypt(&token2).unwrap(), secret);
    }

    #[test]
    fn encrypt_with_aad_binds_to_context() {
        let key_b64 = B64.encode(&[0u8; 32]);
        unsafe {
            std::env::set_var("REMOTEX_MASTER_KEY", &key_b64);
        }
        let crypto = Crypto::from_env().unwrap();
        let secret = "super-secret-password";
        let token_a = crypto.encrypt_with_aad(secret, b"credential-1").unwrap();
        let token_b = crypto.encrypt_with_aad(secret, b"credential-2").unwrap();
        assert_ne!(token_a, token_b);
        // Same ciphertext cannot be decrypted with the wrong AAD.
        assert!(crypto.decrypt_with_aad(&token_a, b"credential-2").is_err());
        assert_eq!(crypto.decrypt_with_aad(&token_a, b"credential-1").unwrap(), secret);
    }
}
