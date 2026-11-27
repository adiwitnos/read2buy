pub mod password;
pub mod rate_limit;
pub mod session;
pub mod tokens;
pub mod turnstile;

pub use password::{hash_argon2, validate_strong_password, verify_and_check_upgrade, PasswordCheck};
pub use rate_limit::RateLimiter;
pub use session::{DbSessionManager, SessionData};
pub use tokens::{
    email_verification_hash, generate_reset_token, hash_reset_token, verify_email_hash,
    verify_reset_token,
};
pub use turnstile::TurnstileVerifier;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn verifies_laravel_2y_bcrypt_and_flags_rehash_then_verifies_argon2() {
        // Generate a bcrypt $2b$ hash and rewrite prefix to Laravel's $2y$ format
        let raw_b = bcrypt::hash("Secret123!", 4).unwrap();
        let laravel_2y = raw_b.replacen("$2b$", "$2y$", 1);
        assert!(laravel_2y.starts_with("$2y$"));

        let check_legacy = verify_and_check_upgrade("Secret123!", &laravel_2y).unwrap();
        assert!(check_legacy.valid);
        assert!(check_legacy.needs_rehash);

        let wrong = verify_and_check_upgrade("WrongPass!", &laravel_2y).unwrap();
        assert!(!wrong.valid);

        let argon_hash = hash_argon2("Secret123!").unwrap();
        assert!(argon_hash.starts_with("$argon2id$"));
        let check_argon = verify_and_check_upgrade("Secret123!", &argon_hash).unwrap();
        assert!(check_argon.valid);
        assert!(!check_argon.needs_rehash);
    }

    #[test]
    fn enforces_password_complexity_rules() {
        assert!(validate_strong_password("short1!").is_err());
        assert!(validate_strong_password("alllowercase1!").is_err());
        assert!(validate_strong_password("NoDigitsHere!").is_err());
        assert!(validate_strong_password("NoSymbol123").is_err());
        assert!(validate_strong_password("StrongPass1!").is_ok());
    }

    #[test]
    fn email_and_reset_tokens_verify_in_constant_time() {
        let h = email_verification_hash("User@Example.COM");
        assert!(verify_email_hash("user@example.com", &h));
        assert!(!verify_email_hash("other@example.com", &h));

        let (raw, digest) = generate_reset_token();
        assert!(verify_reset_token(&raw, &digest));
        assert!(!verify_reset_token("tampered", &digest));
    }

    #[test]
    fn rate_limiter_throttles_above_limit() {
        let rl = RateLimiter::new(60);
        assert!(rl.allow("login:1.2.3.4", 2));
        assert!(rl.allow("login:1.2.3.4", 2));
        assert!(!rl.allow("login:1.2.3.4", 2));
    }
}
