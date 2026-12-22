//! License checks against the Fast server (`/api/client`).
//!
//! Every answer is signed with the application's Ed25519 key and echoes the
//! nonce that was sent, so a fake server or a replayed answer is rejected.

use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, VerifyingKey};
use serde_json::Value;

pub const HOST: &str = "fastauth.site";
pub const APP_NAME: &str = "ArgentWin";
pub const OWNER_ID: &str = "2FPeiaHyzw";
/// The version set in the Fast panel, not the program's own.
pub const APP_VERSION: &str = "1.0";
/// Public by design: it only verifies signatures.
pub const PUBLIC_KEY: &str = "zaZXjo3XKX2PeOKhQn5Iv0XYimJr39v2yoYVpAMeQsI=";

/// How far the server's clock may be from this computer's, in seconds.
const MAX_SKEW: u64 = 120;

/// Why a signed answer was not accepted.
#[derive(Debug, PartialEq, Eq)]
pub enum Rejected {
    Signature,
    Stale,
    /// The server said no; its message.
    Denied(String),
}

/// The answer in `body`, only if `signature` (base64) is the server's over
/// exactly those bytes, it answers `nonce`, it is recent and it says yes.
pub fn verify(
    body: &[u8],
    signature: &str,
    public_key: &str,
    nonce: &str,
    now: u64,
) -> Result<Value, Rejected> {
    let key: [u8; 32] = STANDARD
        .decode(public_key)
        .ok()
        .and_then(|bytes| bytes.try_into().ok())
        .ok_or(Rejected::Signature)?;
    let key = VerifyingKey::from_bytes(&key).map_err(|_| Rejected::Signature)?;
    let signature = STANDARD
        .decode(signature.trim())
        .ok()
        .and_then(|bytes| Signature::from_slice(&bytes).ok())
        .ok_or(Rejected::Signature)?;
    key.verify_strict(body, &signature)
        .map_err(|_| Rejected::Signature)?;
    let answer: Value = serde_json::from_slice(body).map_err(|_| Rejected::Signature)?;
    let time = answer["ts"].as_u64().ok_or(Rejected::Stale)?;
    if answer["nonce"].as_str() != Some(nonce) || now.abs_diff(time) > MAX_SKEW {
        return Err(Rejected::Stale);
    }
    if answer["ok"].as_bool() != Some(true) {
        let message = answer["message"].as_str().unwrap_or_default();
        return Err(Rejected::Denied(message.to_string()));
    }
    Ok(answer)
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};

    use super::*;

    fn signed(body: &str) -> (String, String) {
        let key = SigningKey::from_bytes(&[7; 32]);
        (
            STANDARD.encode(key.sign(body.as_bytes()).to_bytes()),
            STANDARD.encode(key.verifying_key().to_bytes()),
        )
    }

    const YES: &str = r#"{"nonce":"abcdefgh","ok":true,"ts":1000}"#;

    #[test]
    fn accepts_only_the_signed_fresh_answer_to_this_request() {
        let (signature, key) = signed(YES);
        let check = |body: &str, nonce, now| verify(body.as_bytes(), &signature, &key, nonce, now);
        assert!(check(YES, "abcdefgh", 1100).is_ok());
        assert_eq!(check(YES, "other-nonce", 1100), Err(Rejected::Stale));
        assert_eq!(check(YES, "abcdefgh", 2000), Err(Rejected::Stale));
        let forged = YES.replace("1000", "1001");
        assert_eq!(check(&forged, "abcdefgh", 1100), Err(Rejected::Signature));
    }

    #[test]
    fn a_signed_no_is_a_no() {
        let body = r#"{"message":"Banned","nonce":"abcdefgh","ok":false,"ts":1000}"#;
        let (signature, key) = signed(body);
        assert_eq!(
            verify(body.as_bytes(), &signature, &key, "abcdefgh", 1000),
            Err(Rejected::Denied("Banned".into()))
        );
    }

    #[test]
    fn the_built_in_key_is_a_valid_key() {
        let bytes: [u8; 32] = STANDARD
            .decode(PUBLIC_KEY)
            .ok()
            .and_then(|bytes| bytes.try_into().ok())
            .unwrap_or_default();
        assert!(VerifyingKey::from_bytes(&bytes).is_ok());
        assert_ne!(bytes, [0; 32]);
    }
}
