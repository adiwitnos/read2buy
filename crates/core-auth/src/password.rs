use argon2::{
    password_hash::{rand_core::OsRng, PasswordHash, PasswordHasher, PasswordVerifier, SaltString},
    Argon2,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum PasswordError {
    #[error("Failed to hash password")]
    HashFailed,
    #[error("Unrecognized stored password hash format")]
    InvalidStoredHash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PasswordCheck {
    pub valid: bool,
    pub needs_rehash: bool,
}

pub fn hash_argon2(plain: &str) -> Result<String, PasswordError> {
    let salt = SaltString::generate(&mut OsRng);
    Argon2::default()
        .hash_password(plain.as_bytes(), &salt)
        .map(|h| h.to_string())
        .map_err(|_| PasswordError::HashFailed)
}

/// Verifies either Argon2id (`$argon2id$...`) or Laravel/PHP bcrypt (`$2y$...`, `$2b$...`, `$2a$...`).
/// Any valid legacy bcrypt hash is flagged with `needs_rehash = true` so login upgrades it to Argon2id.
pub fn verify_and_check_upgrade(plain: &str, stored_hash: &str) -> Result<PasswordCheck, PasswordError> {
    if stored_hash.starts_with("$argon2") {
        let parsed = PasswordHash::new(stored_hash).map_err(|_| PasswordError::InvalidStoredHash)?;
        let valid = Argon2::default()
            .verify_password(plain.as_bytes(), &parsed)
            .is_ok();
        return Ok(PasswordCheck {
            valid,
            needs_rehash: false,
        });
    }

    if stored_hash.starts_with("$2y$")
        || stored_hash.starts_with("$2b$")
        || stored_hash.starts_with("$2a$")
    {
        // Normalize Laravel's $2y$ prefix to $2b$ if needed; bcrypt crate handles $2b$/$2a$ and $2y$.
        let normalized = if let Some(rest) = stored_hash.strip_prefix("$2y$") {
            format!("$2b${rest}")
        } else {
            stored_hash.to_string()
        };
        let valid = bcrypt::verify(plain, &normalized).unwrap_or(false);
        return Ok(PasswordCheck {
            valid,
            needs_rehash: valid,
        });
    }

    Err(PasswordError::InvalidStoredHash)
}

/// Enforces BursaJodoh registration complexity: >= 8 chars, upper, lower, digit, symbol.
pub fn validate_strong_password(password: &str) -> Result<(), &'static str> {
    if password.chars().count() < 8 {
        return Err("Kata sandi minimal terdiri dari 8 karakter.");
    }
    let has_lower = password.chars().any(|c| c.is_ascii_lowercase());
    let has_upper = password.chars().any(|c| c.is_ascii_uppercase());
    let has_digit = password.chars().any(|c| c.is_ascii_digit());
    let has_symbol = password.chars().any(|c| !c.is_alphanumeric());
    if !(has_lower && has_upper && has_digit && has_symbol) {
        return Err("Kata sandi harus mengandung huruf besar, huruf kecil, angka, dan simbol.");
    }
    Ok(())
}
