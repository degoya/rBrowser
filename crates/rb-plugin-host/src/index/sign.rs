//! The signed document a plugin index travels in, and its freshness rules (RB-091-01).
//!
//! The format is `rb_sign::document` (RB-100-38), shared with the update manifest and re-exported
//! here under its old paths; the index reads it strictly ([`SignedDocument::parse`]: no unknown
//! field, at most `rb_sign::MAX_SIGNATURES` signatures). **The payload is signed as the bytes it
//! arrived as**, and **every signature is bound to a domain string** (`rbrowser.plugin-index.v1`,
//! [`crate::index::PLUGIN_INDEX_DOMAIN`]) hashed before the payload, so a signature over an index
//! cannot be lifted onto another kind of document under the same key, nor an update manifest
//! (`rbrowser.update-manifest.v1`) onto an index - the official index is signed with the plugin
//! release key, which also signs the first-party packages.
//!
//! What is the index's alone stays here: who may sign it ([`IndexSigners`]), its refusals
//! ([`SignatureError`]) and its freshness. **Freshness**: a signature says who wrote a document,
//! never when. The sequence never goes backwards, `expires_at` bounds how long a replay stays
//! useful on a first contact, and an `issued_at` further ahead than clock skew explains is
//! refused.

use anyhow::Result;
use ed25519_dalek::VerifyingKey;
/// The signed-document format, shared with the update manifest (`rb_sign::document`).
pub use rb_sign::{ALGORITHM_ED25519, DocumentSignature, SignedDocument, sign_document};
use rb_sign::{Signers, VerifyError};
use time::{OffsetDateTime, SignedDuration};

use crate::sign::{TrustStore, root_store};

/// How far ahead of local time an `issued_at` may sit before it stops being clock skew.
pub const MAX_CLOCK_SKEW_MINUTES: i64 = 60;

/// The keys an index may be signed with.
#[derive(Clone, Debug)]
pub enum IndexSigners {
    /// The official catalogue: the plugin roots compiled into the app, by key id.
    Roots(TrustStore),
    /// A repository a person added: exactly this key, whatever key id the document names - a
    /// repository is known by its key, not by a name it chooses.
    Pinned(VerifyingKey),
}

impl IndexSigners {
    /// The official catalogue's signers: the compiled-in plugin release key(s).
    ///
    /// # Errors
    ///
    /// A root does not decode.
    pub fn official() -> Result<Self> {
        Ok(Self::Roots(root_store()?))
    }
}

impl Signers for IndexSigners {
    type Error = SignatureError;

    fn key(&self, key_id: &str) -> Result<Option<VerifyingKey>> {
        match self {
            Self::Roots(store) => store.key(key_id),
            Self::Pinned(key) => Ok(Some(*key)),
        }
    }

    /// No index is withdrawn by its digest: a superseded index is refused by its sequence and its
    /// expiry ([`check_freshness`]), as before the format moved to `rb-sign`.
    fn is_revoked(&self, _digest: &[u8; 32]) -> Result<bool> {
        Ok(false)
    }
}

/// Why a signed document was not accepted.
#[derive(Debug, thiserror::Error)]
pub enum SignatureError {
    /// No signature named a key this repository is trusted with.
    #[error("no signature from a trusted key (saw: {key_ids})")]
    Untrusted { key_ids: String },
    /// A signature named a trusted key but did not verify: tampering or corruption.
    #[error("the signature from {key_id} does not verify")]
    BadSignature { key_id: String },
    /// The bytes are no signed document.
    #[error(transparent)]
    Malformed(#[from] anyhow::Error),
}

impl From<VerifyError> for SignatureError {
    fn from(error: VerifyError) -> Self {
        match error {
            VerifyError::UntrustedKey { key_ids } => Self::Untrusted { key_ids },
            VerifyError::BadSignature { key_id } => Self::BadSignature { key_id },
            // Never raised for an index: `IndexSigners::is_revoked` withdraws nothing. Mapped
            // rather than left out, so a refusal can never turn into an acceptance.
            VerifyError::Revoked => Self::Malformed(anyhow::anyhow!("this index has been revoked")),
            VerifyError::Other(error) => Self::Malformed(error),
        }
    }
}

/// The freshness fields of a signed index.
#[derive(Clone, Copy, Debug)]
pub struct Freshness {
    /// The publisher's monotonic counter.
    pub sequence: u64,
    /// When the publisher says it signed this.
    pub issued_at: OffsetDateTime,
    /// After this instant the document is stale even if nothing newer has been seen.
    pub expires_at: OffsetDateTime,
}

/// Why a document was refused as stale.
#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum StaleError {
    #[error("index sequence {saw} is older than the {known} already accepted")]
    Replayed { saw: u64, known: u64 },
    #[error("the index expired at {}", crate::utc::display(.expires_at))]
    Expired { expires_at: OffsetDateTime },
    #[error(
        "the index is issued {}, further ahead than clock skew explains",
        crate::utc::display(.issued_at)
    )]
    FromTheFuture { issued_at: OffsetDateTime },
}

/// Checks `candidate` against the highest sequence already accepted from the same repository;
/// `known` is `None` on a first contact, where only the expiry and the skew bound apply.
///
/// The same sequence is a replay; the caller passes `None` when the bytes are exactly the ones
/// already accepted (an unchanged index fetched again), and checks its floor itself.
///
/// # Errors
///
/// See [`StaleError`].
pub fn check_freshness(
    candidate: Freshness,
    known: Option<u64>,
    now: OffsetDateTime,
) -> Result<(), StaleError> {
    if let Some(known) = known
        && candidate.sequence <= known
    {
        return Err(StaleError::Replayed {
            saw: candidate.sequence,
            known,
        });
    }
    if now > candidate.expires_at {
        return Err(StaleError::Expired {
            expires_at: candidate.expires_at,
        });
    }
    if candidate.issued_at > now + SignedDuration::minutes(MAX_CLOCK_SKEW_MINUTES) {
        return Err(StaleError::FromTheFuture {
            issued_at: candidate.issued_at,
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "sign_tests.rs"]
mod tests;
