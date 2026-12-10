//! rBrowser's signing primitives, defined once for both crates that verify what they download
//! (RB-100-38): the self-update (`rb-update`, the update manifest) and the plugin host
//! (`rb-plugin-host`, plugin packages and the plugin index).
//!
//! * [`digest`] - the length-prefixed framing every signature is taken over.
//! * [`detached`] - one base64 Ed25519 signature over a digest.
//! * [`trust`] - the keys a verifier trusts by key id, and documents withdrawn by digest.
//! * [`document`] - the signed-document format: a payload kept as its bytes, signatures bound to
//!   a domain string. The strict form ([`SignedDocument::parse`]) is the plugin index's, the
//!   lenient one ([`SignedDocument::parse_lenient`]) the update manifest's.
//! * [`utc`] - the UTC instants of the signed documents as text.
//! * [`fetch`] - the user agent, the https-only client rules and the bounded body read.
//!
//! What stays with each crate: its domain string (`rbrowser.update-manifest.v1`,
//! `rbrowser.plugin-index.v1`), its compiled-in roots, its revocation list and its freshness
//! rules - so no plugin key can ever sign an update and no update manifest passes as an index.
//! Both crates re-export what they took from here under their old paths.

pub mod detached;
pub mod digest;
pub mod document;
pub mod fetch;
pub mod trust;
pub mod utc;

pub use detached::{sign_detached, verify_detached, verify_detached_bytes};
pub use digest::{DigestBuilder, hex, hex_sha256, is_sha256};
pub use document::{
    ALGORITHM_ED25519, DocumentSignature, MAX_REPORTED_KEY_ID_CHARS, MAX_REPORTED_KEY_IDS,
    MAX_SIGNATURES, MAX_VERIFIED_SIGNATURES, SignedDocument, Signers, VerifyError, sign_document,
};
pub use trust::{TrustStore, decode_public_key, key_fingerprint};
