use ed25519_dalek::SigningKey;
use serde::{Deserialize, Serialize};

use super::*;

const DOMAIN: &str = "rbrowser.test-document.v1";

#[derive(Debug, Deserialize, PartialEq, Serialize)]
struct Payload {
    channel: String,
    version: String,
}

fn payload() -> Payload {
    Payload {
        channel: "stable".to_owned(),
        version: "1.0.0".to_owned(),
    }
}

fn signed(key: &SigningKey, key_id: &str) -> (SignedDocument, TrustStore) {
    let document = sign_document(DOMAIN, key_id, key, &payload()).expect("sign");
    let trust = TrustStore::new();
    trust
        .trust(key_id.to_owned(), key.verifying_key())
        .expect("trust");
    (document, trust)
}

#[test]
fn a_signed_document_round_trips_through_json() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (document, trust) = signed(&key, "release");
    let encoded = serde_json::to_vec(&document).expect("encode");
    let parsed = SignedDocument::parse(&encoded).expect("parse");
    let read: Payload = parsed.verify(DOMAIN, &trust).expect("verify");
    assert_eq!(read, payload());
}

/// The whole point of the length-prefixed domain field.
#[test]
fn a_signature_does_not_carry_over_to_another_document_kind() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (document, trust) = signed(&key, "release");
    let result: Result<Payload, _> = document.verify("rbrowser.plugin-index.v1", &trust);
    assert!(matches!(result, Err(VerifyError::BadSignature { .. })));
}

#[test]
fn tampering_with_the_payload_is_detected() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (document, trust) = signed(&key, "release");
    let mut encoded: serde_json::Value =
        serde_json::from_slice(&serde_json::to_vec(&document).expect("encode")).expect("json");
    encoded["payload"]["version"] = serde_json::Value::String("9.9.9".to_owned());
    let tampered =
        SignedDocument::parse(&serde_json::to_vec(&encoded).expect("encode")).expect("parse");
    let result: Result<Payload, _> = tampered.verify(DOMAIN, &trust);
    assert!(matches!(result, Err(VerifyError::BadSignature { .. })));
}

#[test]
fn an_unknown_key_is_reported_separately_from_a_broken_signature() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (document, _) = signed(&key, "release");
    let result: Result<Payload, _> = document.verify(DOMAIN, &TrustStore::new());
    assert!(matches!(result, Err(VerifyError::UntrustedKey { .. })));
}

#[test]
fn a_revoked_digest_is_refused_before_the_signature_is_looked_at() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (document, trust) = signed(&key, "release");
    trust
        .revoke_digest(document.digest(DOMAIN))
        .expect("revoke");
    let result: Result<Payload, _> = document.verify(DOMAIN, &trust);
    assert!(matches!(result, Err(VerifyError::Revoked)));
}

#[test]
fn a_signature_in_an_unknown_algorithm_does_not_count() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (mut document, trust) = signed(&key, "release");
    document.signatures[0].algorithm = "rsa".to_owned();
    let result: Result<Payload, _> = document.verify(DOMAIN, &trust);
    assert!(matches!(result, Err(VerifyError::UntrustedKey { .. })));
}

/// RB-100-38: the two production domains stay apart now that both crates sign through here - the
/// same key over an update manifest is no plugin index, and the other way round.
#[test]
fn the_update_manifest_and_the_plugin_index_domains_do_not_verify_each_other() {
    const UPDATE: &str = "rbrowser.update-manifest.v1";
    const INDEX: &str = "rbrowser.plugin-index.v1";
    let key = SigningKey::from_bytes(&[5; 32]);
    let trust = TrustStore::new();
    trust
        .trust("release".to_owned(), key.verifying_key())
        .expect("trust");
    let manifest = sign_document(UPDATE, "release", &key, &payload()).expect("sign");
    let index = sign_document(INDEX, "release", &key, &payload()).expect("sign");
    assert_ne!(manifest.digest(UPDATE), manifest.digest(INDEX));
    let as_index: Result<Payload, _> = manifest.verify(INDEX, &trust);
    assert!(matches!(as_index, Err(VerifyError::BadSignature { .. })));
    let as_manifest: Result<Payload, _> = index.verify(UPDATE, &trust);
    assert!(matches!(as_manifest, Err(VerifyError::BadSignature { .. })));
}

/// A signed document's JSON with `edit` applied.
fn edited(edit: impl FnOnce(&mut serde_json::Value)) -> Vec<u8> {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (document, _) = signed(&key, "release");
    let mut value: serde_json::Value =
        serde_json::from_slice(&serde_json::to_vec(&document).expect("encode")).expect("json");
    edit(&mut value);
    serde_json::to_vec(&value).expect("encode")
}

/// The strict form (the plugin index's) refuses a field it does not know, in the document and in
/// a signature; the lenient form (the update manifest's) reads past it, so an installed build
/// keeps reading the manifests of later releases.
#[test]
fn an_unknown_field_is_refused_strictly_and_read_past_leniently() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (_, trust) = signed(&key, "release");
    let outer = edited(|value| value["comment"] = serde_json::json!("later"));
    let inner = edited(|value| value["signatures"][0]["comment"] = serde_json::json!("later"));
    for bytes in [&outer, &inner] {
        assert!(SignedDocument::parse(bytes).is_err());
        let lenient = SignedDocument::parse_lenient(bytes).expect("lenient");
        let read: Payload = lenient.verify(DOMAIN, &trust).expect("verify");
        assert_eq!(read, payload());
    }
}

/// More than [`MAX_SIGNATURES`] is refused by the strict form only, as before the move.
#[test]
fn too_many_signatures_are_refused_strictly_only() {
    let bytes = edited(|value| {
        let one = value["signatures"][0].clone();
        value["signatures"] = serde_json::Value::Array(vec![one; MAX_SIGNATURES + 1]);
    });
    assert!(SignedDocument::parse(&bytes).is_err());
    assert!(SignedDocument::parse_lenient(&bytes).is_ok());
    let at_the_limit = edited(|value| {
        let one = value["signatures"][0].clone();
        value["signatures"] = serde_json::Value::Array(vec![one; MAX_SIGNATURES]);
    });
    assert!(SignedDocument::parse(&at_the_limit).is_ok());
}

/// Signers of their own: one pinned key whatever id a document names, nothing withdrawn, and an
/// error type of their own built from [`VerifyError`].
struct Pinned(VerifyingKey);

#[derive(Debug)]
enum PinnedError {
    Refused(String),
}

impl From<VerifyError> for PinnedError {
    fn from(error: VerifyError) -> Self {
        Self::Refused(error.to_string())
    }
}

impl Signers for Pinned {
    type Error = PinnedError;

    fn key(&self, _key_id: &str) -> anyhow::Result<Option<VerifyingKey>> {
        Ok(Some(self.0))
    }

    fn is_revoked(&self, _digest: &[u8; 32]) -> anyhow::Result<bool> {
        Ok(false)
    }
}

#[test]
fn other_signers_verify_through_the_same_format_with_their_own_error() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (document, _) = signed(&key, "anything-v7");
    let read: Payload = document
        .verify(DOMAIN, &Pinned(key.verifying_key()))
        .expect("verify");
    assert_eq!(read, payload());
    let other = SigningKey::from_bytes(&[6; 32]);
    let refused = document.verify::<Payload, _>(DOMAIN, &Pinned(other.verifying_key()));
    let Err(PinnedError::Refused(text)) = refused else {
        panic!("another key verified");
    };
    assert_eq!(text, "signature from anything-v7 does not verify");
}

/// Signers trusting one key under every id, counting how often a trusted key was handed out -
/// one Ed25519 verification each.
struct Counting {
    key: VerifyingKey,
    trusted: std::cell::Cell<usize>,
}

impl Signers for Counting {
    type Error = VerifyError;

    fn key(&self, _key_id: &str) -> anyhow::Result<Option<VerifyingKey>> {
        self.trusted.set(self.trusted.get() + 1);
        Ok(Some(self.key))
    }

    fn is_revoked(&self, _digest: &[u8; 32]) -> anyhow::Result<bool> {
        Ok(false)
    }
}

/// A well-formed signature under the id `release` that does not hold for any document here.
fn wrong_signature() -> serde_json::Value {
    let other = SigningKey::from_bytes(&[6; 32]);
    serde_json::json!({
        "key_id": "release",
        "algorithm": ALGORITHM_ED25519,
        "signature": sign_detached(&other, &[0; 32]),
    })
}

/// RB-100-61: the lenient form still reads 10,000 signatures under a trusted id, but `verify`
/// tries at most [`MAX_VERIFIED_SIGNATURES`] of them and answers `BadSignature`.
#[test]
fn verify_tries_at_most_the_bound_of_trusted_signatures() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let bytes = edited(|value| {
        value["signatures"] = serde_json::Value::Array(vec![wrong_signature(); 10_000]);
    });
    let document = SignedDocument::parse_lenient(&bytes).expect("lenient");
    let signers = Counting {
        key: key.verifying_key(),
        trusted: std::cell::Cell::new(0),
    };
    let result: Result<Payload, _> = document.verify(DOMAIN, &signers);
    assert!(matches!(result, Err(VerifyError::BadSignature { .. })));
    assert!(signers.trusted.get() <= MAX_VERIFIED_SIGNATURES);
    assert!(signers.trusted.get() > 0);
}

/// A good signature behind fewer wrong ones than the bound still verifies - the bound costs a
/// manifest of a later release nothing.
#[test]
fn a_good_signature_within_the_bound_still_verifies() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (_, trust) = signed(&key, "release");
    let bytes = edited(|value| {
        let good = value["signatures"][0].clone();
        let mut entries = vec![wrong_signature(); MAX_VERIFIED_SIGNATURES - 1];
        entries.push(good);
        value["signatures"] = serde_json::Value::Array(entries);
    });
    let document = SignedDocument::parse_lenient(&bytes).expect("lenient");
    let read: Payload = document.verify(DOMAIN, &trust).expect("verify");
    assert_eq!(read, payload());
}

/// RB-100-61: 10,000 unknown ids are named at most [`MAX_REPORTED_KEY_IDS`] times, the rest
/// counted.
#[test]
fn an_untrusted_key_error_names_at_most_the_bound_of_ids() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (_, trust) = signed(&key, "release");
    let bytes = edited(|value| {
        let one = value["signatures"][0].clone();
        let entries = (0..10_000)
            .map(|index| {
                let mut entry = one.clone();
                entry["key_id"] = serde_json::json!(format!("unknown-{index}"));
                entry
            })
            .collect();
        value["signatures"] = serde_json::Value::Array(entries);
    });
    let document = SignedDocument::parse_lenient(&bytes).expect("lenient");
    let result: Result<Payload, _> = document.verify(DOMAIN, &trust);
    let Err(error @ VerifyError::UntrustedKey { .. }) = result else {
        panic!("expected UntrustedKey");
    };
    let text = error.to_string();
    assert_eq!(text.matches("unknown-").count(), MAX_REPORTED_KEY_IDS);
    assert!(text.contains("unknown-0"));
    assert!(!text.contains("unknown-9999"));
    assert!(text.contains(&format!("{} more", 10_000 - MAX_REPORTED_KEY_IDS)));
}

/// A key id is cut to [`MAX_REPORTED_KEY_ID_CHARS`] in an error, whichever of the two it is.
#[test]
fn a_long_key_id_is_cut_in_the_error_text() {
    let key = SigningKey::from_bytes(&[5; 32]);
    let (_, trust) = signed(&key, "release");
    let long = "k".repeat(10_000);
    let bytes = edited(|value| value["signatures"][0]["key_id"] = serde_json::json!(long));
    let document = SignedDocument::parse_lenient(&bytes).expect("lenient");
    let untrusted = document
        .verify::<Payload, _>(DOMAIN, &trust)
        .expect_err("untrusted");
    assert!(matches!(untrusted, VerifyError::UntrustedKey { .. }));
    assert!(untrusted.to_string().len() < 200);
    let bad = document
        .verify::<Payload, _>(
            DOMAIN,
            &Pinned(SigningKey::from_bytes(&[6; 32]).verifying_key()),
        )
        .expect_err("bad");
    let PinnedError::Refused(text) = bad;
    assert!(text.len() < 200);
}
