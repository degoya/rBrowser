//! One detached Ed25519 signature over a 32-byte digest, as base64: what a package's
//! `signature.ed25519` member holds and what every [`crate::DocumentSignature`] carries.
//!
//! Once for the update manifest and the plugin host (RB-100-38); before, `rb-update`'s
//! `sign/envelope.rs` and `rb-plugin-host`'s `sign/mod.rs` each held a copy (rCommander's
//! `rc-update` and `rc-plugin-host`, rDownloader's `rd-sign`).

use anyhow::{Context, Result};
use base64::{Engine as _, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, Signer as _, SigningKey, Verifier as _, VerifyingKey};

/// Verifies one base64 Ed25519 signature over `digest`.
///
/// # Errors
///
/// The text is no base64 signature, or it does not verify.
pub fn verify_detached(key: &VerifyingKey, digest: &[u8; 32], encoded: &str) -> Result<()> {
    let raw = STANDARD
        .decode(encoded.trim())
        .context("decode signature")?;
    let signature = Signature::from_slice(&raw).context("invalid Ed25519 signature")?;
    key.verify(digest, &signature)
        .context("signature verification failed")
}

/// [`verify_detached`] over a signature as an archive member holds it.
///
/// # Errors
///
/// The bytes are no UTF-8 base64 signature, or it does not verify.
pub fn verify_detached_bytes(key: &VerifyingKey, digest: &[u8; 32], encoded: &[u8]) -> Result<()> {
    let text = std::str::from_utf8(encoded).context("signature is not UTF-8")?;
    verify_detached(key, digest, text)
}

/// Signs `digest` and returns the base64 form a document and a package store.
#[must_use]
pub fn sign_detached(key: &SigningKey, digest: &[u8; 32]) -> String {
    STANDARD.encode(key.sign(digest).to_bytes())
}

#[cfg(test)]
#[path = "detached_tests.rs"]
mod tests;
