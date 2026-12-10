//! Signatures, freshness and trust for the update manifest: the length-prefixed digest, one
//! signed-document format bound to a domain string, the replay rules and the compiled-in root.
//!
//! Copied and adapted from rCommander's `crates/rc-update/src/sign.rs` (RB-090-02): one role, the
//! update root `rbrowser-update-v1`. The primitives - digest, detached signatures, the trust
//! store, the document format - live in `rb-sign` (RB-100-38), a leaf the plugin host uses too, so
//! the updater still links no Wasmtime; they are re-exported here under their old paths. What is
//! the update's alone stays here: the root table with its placeholder and rotation, the withdrawn
//! manifests and the freshness rules. No plugin key may ever sign an update: the update trusts
//! only its own roots, and its domain string `rbrowser.update-manifest.v1` is not the index's.

pub mod replay;
mod roots;

pub use rb_sign::{
    ALGORITHM_ED25519, DigestBuilder, DocumentSignature, SignedDocument, TrustStore, VerifyError,
    decode_public_key, hex, hex_sha256, is_sha256, key_fingerprint, sign_detached, sign_document,
    verify_detached,
};
pub use replay::{Freshness, StaleError};
pub use roots::{
    EMBEDDED_KEYS, EmbeddedKey, PLACEHOLDER_KEY, REVOKED_DOCUMENTS, RevokedDocument, UPDATE_KEY_ID,
    keys_at, trust_store_at,
};

pub use ed25519_dalek::{SigningKey, VerifyingKey};
