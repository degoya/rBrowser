//! The signed-document format of the update manifest and the plugin index.
//!
//! **The payload is signed as the bytes it arrived as**, kept verbatim in a `RawValue` and never
//! re-serialised: canonicalising JSON before hashing gives a producer and a verifier room to
//! disagree about what "the same document" is (number formats, key order, escapes, duplicates).
//!
//! **Every signature is bound to a domain string.** The digest covers a label before the payload:
//! `rbrowser.update-manifest.v1` (rb-update) or `rbrowser.plugin-index.v1` (rb-plugin-host), so
//! a signature over one kind of document cannot be lifted onto another that happens to parse,
//! even under the same key. The labels belong to their crates; this module takes one as an
//! argument and knows none.
//!
//! **Two reading rules, both explicit.** [`SignedDocument::parse`] is strict - no field it does
//! not know, at most [`MAX_SIGNATURES`] - and is the plugin index's.
//! [`SignedDocument::parse_lenient`] reads past unknown fields and takes any number of signatures
//! and is the update manifest's: an installed build has to keep reading the manifests of every
//! later release, or an envelope field a later `rb-pack` adds would lock it out of updating. The
//! manifest's size bound (`MAX_MANIFEST_BYTES`) bounds how many it reads;
//! [`SignedDocument::verify`] bounds the work and the error text whatever was read: at most
//! [`MAX_VERIFIED_SIGNATURES`] verifications, at most [`MAX_REPORTED_KEY_IDS`] ids of at most
//! [`MAX_REPORTED_KEY_ID_CHARS`] characters in an error (RB-100-61).
//!
//! **Who signs** is the caller's [`Signers`]: rb-update passes its [`TrustStore`] of update roots
//! with the withdrawn manifests, rb-plugin-host its `IndexSigners` (the plugin roots, or the one
//! key a person pinned for a repository). Each brings its own error type.
//!
//! Once for both crates (RB-100-38): `rb-update`'s `sign/envelope.rs` and `rb-plugin-host`'s
//! `index_sign.rs` each held a copy before (rCommander's `rc-update`, rDownloader's `rd-sign`).

use anyhow::{Context, Result};
use ed25519_dalek::{SigningKey, VerifyingKey};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::value::RawValue;

use crate::detached::{sign_detached, verify_detached};
use crate::digest::DigestBuilder;
use crate::trust::TrustStore;

/// The only signature algorithm this format admits.
pub const ALGORITHM_ED25519: &str = "ed25519";
/// Most signatures a document read by [`SignedDocument::parse`] may carry; each is one
/// verification.
pub const MAX_SIGNATURES: usize = 8;
/// Most signatures under a trusted key [`SignedDocument::verify`] tries before it answers
/// [`VerifyError::BadSignature`]. Each is one Ed25519 verification, and the lenient form reads
/// any number of them from the network; a real document carries one per signing key, so the
/// strict form's [`MAX_SIGNATURES`] is room enough and verifies every document `parse` admits.
pub const MAX_VERIFIED_SIGNATURES: usize = MAX_SIGNATURES;
/// Most key ids a [`VerifyError::UntrustedKey`] names; the rest are counted. The text is logged
/// and shown, and the ids come from the network.
pub const MAX_REPORTED_KEY_IDS: usize = MAX_SIGNATURES;
/// Most characters of one key id in an error, an ellipsis included; a real id is a short name.
pub const MAX_REPORTED_KEY_ID_CHARS: usize = 64;

/// One detached signature over a document's payload.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct DocumentSignature {
    /// Which trusted key is claimed - never the key itself, which would verify against itself.
    pub key_id: String,
    /// Always [`ALGORITHM_ED25519`]; present so a future algorithm is a refused value.
    pub algorithm: String,
    /// Base64 of the raw 64-byte signature.
    pub signature: String,
}

/// A payload plus the signatures over it.
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct SignedDocument {
    payload: Box<RawValue>,
    signatures: Vec<DocumentSignature>,
}

/// The update manifest's reading of a document: unknown fields are read past.
#[derive(Deserialize)]
struct LenientDocument {
    payload: Box<RawValue>,
    signatures: Vec<LenientSignature>,
}

/// A signature of a [`LenientDocument`].
#[derive(Deserialize)]
struct LenientSignature {
    key_id: String,
    algorithm: String,
    signature: String,
}

/// Why a document was not accepted: an unknown key, a signature that does not hold, a withdrawn
/// document, or malformed input - four different answers.
#[derive(Debug, thiserror::Error)]
pub enum VerifyError {
    #[error("no signature from a trusted key (saw: {key_ids})")]
    UntrustedKey { key_ids: String },
    #[error("signature from {key_id} does not verify")]
    BadSignature { key_id: String },
    #[error("this document has been revoked")]
    Revoked,
    #[error(transparent)]
    Other(#[from] anyhow::Error),
}

/// The keys a document may be signed with, and the documents withdrawn whoever signed them.
pub trait Signers {
    /// The verifier's own refusal, built from the format's.
    type Error: From<VerifyError>;

    /// The key `key_id` names, if this verifier trusts one under it.
    ///
    /// # Errors
    ///
    /// The keys cannot be read.
    fn key(&self, key_id: &str) -> Result<Option<VerifyingKey>>;

    /// Whether this exact document (its [`SignedDocument::digest`]) has been withdrawn; asked
    /// before any signature is looked at.
    ///
    /// # Errors
    ///
    /// The list cannot be read.
    fn is_revoked(&self, digest: &[u8; 32]) -> Result<bool>;
}

/// The update manifest's signers: the trusted keys and the withdrawn digests of the store.
impl Signers for TrustStore {
    type Error = VerifyError;

    fn key(&self, key_id: &str) -> Result<Option<VerifyingKey>> {
        TrustStore::key(self, key_id)
    }

    fn is_revoked(&self, digest: &[u8; 32]) -> Result<bool> {
        self.is_revoked_digest(digest)
    }
}

impl SignedDocument {
    /// Parses a document strictly, without verifying anything: no field this format does not
    /// know, at most [`MAX_SIGNATURES`]. [`Self::verify`] is the only way to its payload.
    ///
    /// # Errors
    ///
    /// The bytes are no signed document, carry an unknown field, or too many signatures.
    pub fn parse(bytes: &[u8]) -> Result<Self> {
        let document: Self = serde_json::from_slice(bytes).context("parse signed document")?;
        anyhow::ensure!(
            document.signatures.len() <= MAX_SIGNATURES,
            "more than {MAX_SIGNATURES} signatures"
        );
        Ok(document)
    }

    /// Parses a document leniently, without verifying anything: unknown fields are read past and
    /// the number of signatures is not bounded - the update manifest's rule (module docs);
    /// [`Self::verify`] tries at most [`MAX_VERIFIED_SIGNATURES`] of them.
    ///
    /// # Errors
    ///
    /// The bytes are no signed document.
    pub fn parse_lenient(bytes: &[u8]) -> Result<Self> {
        let document: LenientDocument =
            serde_json::from_slice(bytes).context("parse signed document")?;
        Ok(Self {
            payload: document.payload,
            signatures: document
                .signatures
                .into_iter()
                .map(|entry| DocumentSignature {
                    key_id: entry.key_id,
                    algorithm: entry.algorithm,
                    signature: entry.signature,
                })
                .collect(),
        })
    }

    /// The digest this document's signatures are taken over: the domain, then the payload's
    /// bytes, each length-prefixed.
    #[must_use]
    pub fn digest(&self, domain: &str) -> [u8; 32] {
        let mut builder = DigestBuilder::new();
        builder.field(domain.as_bytes());
        builder.field(self.payload.get().as_bytes());
        builder.finish()
    }

    /// Verifies against `signers` and returns the parsed payload. A withdrawn document is
    /// refused first; then one valid signature from a trusted key is enough, among the first
    /// [`MAX_VERIFIED_SIGNATURES`] that name one.
    ///
    /// # Errors
    ///
    /// See [`VerifyError`], as `signers` turns it into its own error.
    pub fn verify<T: DeserializeOwned, S: Signers>(
        &self,
        domain: &str,
        signers: &S,
    ) -> Result<T, S::Error> {
        let digest = self.digest(domain);
        if signers.is_revoked(&digest).map_err(VerifyError::Other)? {
            return Err(VerifyError::Revoked.into());
        }
        let mut named_a_trusted_key = None;
        let mut tried = 0;
        for entry in &self.signatures {
            if entry.algorithm != ALGORITHM_ED25519 {
                continue;
            }
            let Some(key) = signers.key(&entry.key_id).map_err(VerifyError::Other)? else {
                continue;
            };
            named_a_trusted_key = Some(entry.key_id.as_str());
            if verify_detached(&key, &digest, &entry.signature).is_ok() {
                return serde_json::from_str(self.payload.get())
                    .context("parse signed document payload")
                    .map_err(|error| VerifyError::Other(error).into());
            }
            tried += 1;
            if tried >= MAX_VERIFIED_SIGNATURES {
                break;
            }
        }
        Err(match named_a_trusted_key {
            // A trusted key was named and did not hold: tampering or corruption, not trust.
            Some(key_id) => VerifyError::BadSignature {
                key_id: reported_key_id(key_id),
            },
            None => VerifyError::UntrustedKey {
                key_ids: reported_key_ids(&self.signatures),
            },
        }
        .into())
    }
}

/// A key id from the network as an error names it: cut to [`MAX_REPORTED_KEY_ID_CHARS`].
fn reported_key_id(key_id: &str) -> String {
    rb_util::text::cut_ellipsis(key_id, MAX_REPORTED_KEY_ID_CHARS)
}

/// The first [`MAX_REPORTED_KEY_IDS`] ids of `signatures`, each cut, and how many more there are.
fn reported_key_ids(signatures: &[DocumentSignature]) -> String {
    let mut text = signatures
        .iter()
        .take(MAX_REPORTED_KEY_IDS)
        .map(|entry| reported_key_id(&entry.key_id))
        .collect::<Vec<_>>()
        .join(", ");
    let more = signatures.len().saturating_sub(MAX_REPORTED_KEY_IDS);
    if more > 0 {
        text.push_str(&format!(" and {more} more"));
    }
    text
}

/// Wraps `payload` in a document signed by `key` under `key_id` for `domain`.
///
/// # Errors
///
/// The payload does not serialise to JSON.
pub fn sign_document<T: Serialize>(
    domain: &str,
    key_id: &str,
    key: &SigningKey,
    payload: &T,
) -> Result<SignedDocument> {
    let serialised = serde_json::to_string(payload).context("serialise document payload")?;
    let raw = RawValue::from_string(serialised).context("payload is not a JSON value")?;
    let mut document = SignedDocument {
        payload: raw,
        signatures: Vec::new(),
    };
    let digest = document.digest(domain);
    document.signatures.push(DocumentSignature {
        key_id: key_id.to_owned(),
        algorithm: ALGORITHM_ED25519.to_owned(),
        signature: sign_detached(key, &digest),
    });
    Ok(document)
}

#[cfg(test)]
#[path = "document_tests.rs"]
mod tests;
