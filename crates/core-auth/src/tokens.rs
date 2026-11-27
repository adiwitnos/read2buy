use rand::{distributions::Alphanumeric, Rng};
use sha1::{Digest as _, Sha1};
use sha2::Sha256;
use subtle::ConstantTimeEq;

/// Generates Laravel-compatible SHA-1 hex hash of email for `/email/verify/{id}/{hash}`.
pub fn email_verification_hash(email: &str) -> String {
    let mut hasher = Sha1::new();
    hasher.update(email.trim().to_lowercase().as_bytes());
    hex::encode(hasher.finalize())
}

pub fn verify_email_hash(email: &str, provided_hash: &str) -> bool {
    let expected = email_verification_hash(email);
    expected.as_bytes().ct_eq(provided_hash.trim().as_bytes()).into()
}

/// Generates `(raw_token, sha256_hex_digest)` for `password_reset_tokens`.
pub fn generate_reset_token() -> (String, String) {
    let raw: String = rand::thread_rng()
        .sample_iter(&Alphanumeric)
        .take(64)
        .map(char::from)
        .collect();
    let digest = hash_reset_token(&raw);
    (raw, digest)
}

pub fn hash_reset_token(raw_token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(raw_token.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn verify_reset_token(raw_token: &str, stored_digest: &str) -> bool {
    let computed = hash_reset_token(raw_token);
    computed.as_bytes().ct_eq(stored_digest.as_bytes()).into()
}
