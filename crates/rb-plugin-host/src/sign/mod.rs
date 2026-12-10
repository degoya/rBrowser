//! Signatures, digests and trust for plugin packages: the length-prefixed digest, detached
//! Ed25519 signatures over it, the keys this installation trusts and the roots compiled in.
//!
//! Copied from rCommander's `crates/rc-plugin-host/src/sign.rs` and `sign/` (themselves from
//! rDownloader's `rd-sign`), unchanged in substance. The primitives - digest, detached
//! signatures, the trust store - live in `rb-sign` (RB-100-38), shared with the self-update, and
//! are re-exported here under their old paths; the plugin roots stay here.

mod roots;

pub use rb_sign::{
    DigestBuilder, TrustStore, decode_public_key, hex_sha256, key_fingerprint, sign_detached,
    verify_detached, verify_detached_bytes,
};
pub use roots::{EMBEDDED_KEYS, EmbeddedKey, RELEASE_KEY_ID, root_keys, root_keys_at, root_store};
