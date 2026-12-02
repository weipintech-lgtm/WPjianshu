use aes_gcm::{
    aead::{Aead, KeyInit},
    Aes256Gcm, Nonce,
};
use anyhow::{anyhow, Result};
use hmac::{Hmac, Mac};
use pbkdf2::pbkdf2_hmac;
use rand::RngCore;
use sha2::Sha256;
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

const KDF_SALT: &[u8] = b"sharemouse-rs-pro-v1-kdf-salt-2026";
const KDF_ITERATIONS: u32 = 100_000;
const NONCE_LEN: usize = 12;

#[derive(Clone)]
pub struct CryptoContext {
    key: [u8; 32],
    enabled: bool,
}

impl CryptoContext {
    pub fn from_password(password: &str, enabled: bool) -> Self {
        let mut key = [0u8; 32];
        pbkdf2_hmac::<Sha256>(password.as_bytes(), KDF_SALT, KDF_ITERATIONS, &mut key);
        Self { key, enabled }
    }

    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Computes a short non-reversible fingerprint of the shared key for LAN discovery matching.
    pub fn discovery_fingerprint(&self) -> [u8; 8] {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&self.key)
            .expect("HMAC accepts any key length");
        mac.update(b"sharemouse-rs-discovery-fp");
        let full = mac.finalize().into_bytes();
        let mut fp = [0u8; 8];
        fp.copy_from_slice(&full[..8]);
        fp
    }

    /// Computes a per-device HMAC-SHA256 handshake token to verify matching passwords.
    pub fn handshake_token(&self, device_id: Uuid) -> [u8; 32] {
        let mut mac = <HmacSha256 as Mac>::new_from_slice(&self.key)
            .expect("HMAC accepts any key length");
        mac.update(b"sharemouse-rs-handshake-v1");
        mac.update(device_id.as_bytes());
        let bytes = mac.finalize().into_bytes();
        let mut out = [0u8; 32];
        out.copy_from_slice(&bytes);
        out
    }

    pub fn verify_handshake_token(&self, device_id: Uuid, token: &[u8; 32]) -> bool {
        let expected = self.handshake_token(device_id);
        // Constant-time comparison
        let mut diff = 0u8;
        for (a, b) in expected.iter().zip(token.iter()) {
            diff |= a ^ b;
        }
        diff == 0
    }

    /// Encrypts plaintext using AES-256-GCM with a fresh 96-bit random nonce.
    /// Frame format when enabled: `[12-byte nonce][ciphertext + 16-byte tag]`.
    pub fn seal(&self, plaintext: &[u8]) -> Result<Vec<u8>> {
        if !self.enabled {
            return Ok(plaintext.to_vec());
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| anyhow!("cipher init failed: {e}"))?;
        let mut nonce_bytes = [0u8; NONCE_LEN];
        rand::thread_rng().fill_bytes(&mut nonce_bytes);
        let nonce = Nonce::from_slice(&nonce_bytes);
        let ciphertext = cipher
            .encrypt(nonce, plaintext)
            .map_err(|e| anyhow!("AES-256-GCM encryption failed: {e}"))?;

        let mut frame = Vec::with_capacity(NONCE_LEN + ciphertext.len());
        frame.extend_from_slice(&nonce_bytes);
        frame.extend_from_slice(&ciphertext);
        Ok(frame)
    }

    /// Decrypts and authenticates an AES-256-GCM frame.
    pub fn open(&self, frame: &[u8]) -> Result<Vec<u8>> {
        if !self.enabled {
            return Ok(frame.to_vec());
        }
        if frame.len() < NONCE_LEN + 16 {
            return Err(anyhow!("encrypted frame too short"));
        }
        let cipher = Aes256Gcm::new_from_slice(&self.key)
            .map_err(|e| anyhow!("cipher init failed: {e}"))?;
        let nonce = Nonce::from_slice(&frame[..NONCE_LEN]);
        let plaintext = cipher
            .decrypt(nonce, &frame[NONCE_LEN..])
            .map_err(|_| anyhow!("AES-256-GCM decryption failed (wrong password or tampered data)"))?;
        Ok(plaintext)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_aes_gcm_roundtrip_and_tamper_detection() {
        let ctx = CryptoContext::from_password("my-secret-pass", true);
        let msg = b"hello sharemouse pro encrypted payload";
        let mut sealed = ctx.seal(msg).expect("seal should succeed");
        assert_ne!(sealed.as_slice(), msg);

        let opened = ctx.open(&sealed).expect("open should succeed");
        assert_eq!(opened.as_slice(), msg);

        // Tampering with ciphertext must fail authentication
        let last = sealed.len() - 1;
        sealed[last] ^= 0xFF;
        assert!(ctx.open(&sealed).is_err());

        // Wrong password must fail
        let wrong_ctx = CryptoContext::from_password("wrong-pass", true);
        let sealed2 = ctx.seal(msg).unwrap();
        assert!(wrong_ctx.open(&sealed2).is_err());
    }

    #[test]
    fn test_handshake_token_verification() {
        let ctx_a = CryptoContext::from_password("team-kvm-2026", true);
        let ctx_b = CryptoContext::from_password("team-kvm-2026", true);
        let ctx_c = CryptoContext::from_password("other-pass", true);
        let id = Uuid::new_v4();

        let token = ctx_a.handshake_token(id);
        assert!(ctx_b.verify_handshake_token(id, &token));
        assert!(!ctx_c.verify_handshake_token(id, &token));
    }
}
