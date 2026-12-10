//! The framing every signature of rBrowser is taken over: **every field is length-prefixed** with
//! its big-endian `u64` length. Concatenating `"ab" + "c"` and `"a" + "bc"` gives the same bytes,
//! so a hash over a bare concatenation lets an attacker move a member boundary without changing the
//! digest; the length before each field removes that freedom.
//!
//! The framing is **frozen**: every `.rbplugin` and every published update manifest is signed with
//! it. `digest_tests.rs` pins it with rDownloader's byte-literal vector, so all three projects
//! keep one framing.
//!
//! Once for the update manifest and the plugin host (RB-100-38); before, `rb-update`'s
//! `sign/digest.rs` and `rb-plugin-host`'s `sign/digest.rs` each held a copy (rCommander's
//! `rc-update` and `rc-plugin-host`, rDownloader's `rd-sign`).

use sha2::{Digest, Sha256};

/// Accumulates the length-prefixed payload that gets signed.
///
/// Fields are hashed in call order; [`DigestBuilder::named_fields`] sorts, for input that has no
/// order of its own.
#[derive(Clone, Debug, Default)]
pub struct DigestBuilder {
    hasher: Sha256,
}

impl DigestBuilder {
    /// Starts an empty payload.
    #[must_use]
    pub fn new() -> Self {
        Self {
            hasher: Sha256::new(),
        }
    }

    /// Appends one length-prefixed field.
    pub fn field(&mut self, bytes: &[u8]) -> &mut Self {
        self.hasher.update((bytes.len() as u64).to_be_bytes());
        self.hasher.update(bytes);
        self
    }

    /// Appends a count-prefixed set of `(name, bytes)` pairs, sorted by name: they come from a
    /// directory listing or a map, and a digest that depended on their order would be
    /// reproducible only by accident.
    pub fn named_fields(&mut self, entries: &[(String, Vec<u8>)]) -> &mut Self {
        let mut sorted: Vec<&(String, Vec<u8>)> = entries.iter().collect();
        sorted.sort_by(|left, right| left.0.cmp(&right.0));
        self.hasher.update((sorted.len() as u64).to_be_bytes());
        for (name, bytes) in sorted {
            self.field(name.as_bytes());
            self.field(bytes);
        }
        self
    }

    /// Finishes the payload.
    #[must_use]
    pub fn finish(self) -> [u8; 32] {
        self.hasher.finalize().into()
    }
}

/// Lowercase hex of `bytes` (`rb_util::hex`), under the path `rb_update::sign` always used.
pub use rb_util::hex;

/// 64 lowercase hexadecimal digits: the form of every SHA-256 a manifest or a journal names.
#[must_use]
pub fn is_sha256(value: &str) -> bool {
    value.len() == 64
        && value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// Hex SHA-256 of `bytes`: the form every digest in a manifest and every key fingerprint takes.
#[must_use]
pub fn hex_sha256(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

#[cfg(test)]
#[path = "digest_tests.rs"]
mod tests;
