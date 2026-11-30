//! An image's chunks, cut once per file version (Charge 9 review M3, the approach of
//! image-overlay's `cache.rs`).
//!
//! The panel loads an image in chunks of [`CHUNK_BYTES`] (`load`). Answering each chunk from the
//! image meant reading and fingerprinting the whole file again: an 8 MiB full-page screenshot
//! took some 175 full reads. So the first chunk
//! (`offset` 0) cuts the version it read into
//! `.rbrowser/out/screenshot-editor/chunks/<hash>/<index>.b64` (the answer's base64 text) and
//! writes `bytes` (the file's length) last; a later chunk that names the `hash` of the first is
//! then one small read. The folder is named by the fingerprint the panel holds, so a version
//! never changes under a panel that is loading it.
//!
//! What is cut is the image the panel shows (RB-099-24): the original, or the scaled preview of
//! one too large for a canvas (`crate::preview`), read part by part ([`ReadPart`]) - an original
//! in ranges, so it may exceed one read, up to [`MAX_BYTES`].
//!
//! Whatever does not fit - no `bytes`, a chunk file of the wrong length (a write still under
//! way), a hash that is no fingerprint, an offset between chunks - is answered from the image as
//! before, which also reports a changed file. The folder lies in `out/`, which
//! `.rbrowser/.gitignore` keeps out of git; at most [`MAX_VERSIONS`] versions are cut (the plugin
//! cannot delete), beyond them the chunks come from the image. Deleting the folder clears it.
//!
//! One region of a version at full resolution (the panel's tiles of a large image, RB-099-24) is
//! cut inside its version's folder, in one of [`MAX_REGIONS`] slots `<hash>/regions/<slot>/`
//! ([`slot_key`]; which region a slot holds is `crate::slots`'): never under the name of the
//! whole image or its preview, and only once the version itself is cut, so the regions add no
//! version beside [`MAX_VERSIONS`]. A new region takes the oldest slot when all are used.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rb_plugin_api::PluginHost;

use crate::paths::OWN_ROOT;
use crate::tools::CHUNK_BYTES;

/// The cut versions, relative to the plugin's out folder (`out.write`).
pub const CHUNKS_DIR: &str = "chunks";
/// The most versions cut; beyond them every chunk is read from the image.
pub const MAX_VERSIONS: usize = 32;
/// The slots of a version's regions ([`slot_key`]).
pub const MAX_REGIONS: usize = 128;
/// The folder of a version's regions.
pub const REGIONS_DIR: &str = "regions";
/// The file a cut version ends with: the image's length in bytes.
const LENGTH_FILE: &str = "bytes";
/// The largest image the panel loads and the cache cuts (2789 chunks).
pub const MAX_BYTES: usize = 128 * 1024 * 1024;
/// The bytes one [`ReadPart`] asks for: whole chunks, within one host read.
const PART_BYTES: usize = rb_plugin_api::MAX_IO_BYTES / CHUNK_BYTES * CHUNK_BYTES;

/// Reads `length` bytes from `offset` of the version being cut.
pub type ReadPart<'a> =
    dyn FnMut(&mut dyn PluginHost, usize, usize) -> Result<Vec<u8>, rb_plugin_api::Failure> + 'a;

/// What the cache holds for one chunk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Cached {
    /// The chunk's base64 text and the image's length.
    Data { data: String, bytes: usize },
    /// The version is cut and ends before the offset.
    PastEnd,
    /// Not cut (or unusable): read the image.
    Missing,
}

/// Whether `hash` is a fingerprint (`tools::fingerprint`: 16 lower-case hex digits) and so a
/// safe folder name.
#[must_use]
pub fn hash_ok(hash: &str) -> bool {
    hash.len() == 16
        && hash
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The cut of slot `slot` of the version `hash`'s regions.
#[must_use]
pub fn slot_key(hash: &str, slot: usize) -> String {
    format!("{hash}/{REGIONS_DIR}/{slot}")
}

/// The version a region's key lies in; `None` for a version's own key.
fn region_of(key: &str) -> Option<&str> {
    key.split_once('/').map(|(hash, _)| hash)
}

/// Whether `key` names a cut: a version's fingerprint, or one of its region slots ([`slot_key`]).
#[must_use]
pub fn key_ok(key: &str) -> bool {
    let mut parts = key.split('/');
    if !parts.next().is_some_and(hash_ok) {
        return false;
    }
    match (parts.next(), parts.next(), parts.next()) {
        (None, _, _) => true,
        (Some(REGIONS_DIR), Some(slot), None) => {
            slot.len() <= 3
                && slot.bytes().all(|byte| byte.is_ascii_digit())
                && slot.parse::<usize>().is_ok_and(|slot| slot < MAX_REGIONS)
        }
        _ => false,
    }
}

fn out_path(key: &str, name: &str) -> String {
    format!("{CHUNKS_DIR}/{key}/{name}")
}

fn read(host: &mut dyn PluginHost, key: &str, name: &str) -> Option<Vec<u8>> {
    host.project_read(&format!("{OWN_ROOT}{}", out_path(key, name)))
        .ok()
}

/// The length of the cut `key`, when it is cut completely.
fn cut_length(host: &mut dyn PluginHost, key: &str) -> Option<usize> {
    let text = String::from_utf8(read(host, key, LENGTH_FILE)?).ok()?;
    text.trim()
        .parse::<usize>()
        .ok()
        .filter(|length| (1..=MAX_BYTES).contains(length))
}

/// Whether the version `hash` is cut completely.
pub fn is_cut(host: &mut dyn PluginHost, hash: &str) -> bool {
    hash_ok(hash) && cut_length(host, hash).is_some()
}

/// Unsets the length of the cut `key` (a region slot about to hold another region): nothing is
/// answered from it, and [`prepare`] cuts it again. Whether that was written.
pub fn forget(host: &mut dyn PluginHost, key: &str) -> bool {
    key_ok(key)
        && host
            .out_write(&out_path(key, LENGTH_FILE), b"0")
            .map_err(|failure| not_written(host, &failure))
            .is_ok()
}

/// FNV-1a, 64 bit, from [`FNV_START`], carried on over `bytes`: an image version's fingerprint,
/// the name of its folder here.
#[must_use]
pub fn fnv(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

/// The FNV-1a offset basis.
pub const FNV_START: u64 = 0xcbf2_9ce4_8422_2325;

/// What [`prepare`] cuts under a version's fingerprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source {
    /// The image itself: the bytes cut must have the fingerprint, so a file replaced while it
    /// is read is never cut under the old one's name (review of RB-099-24). One that fits one
    /// chunk is not cut.
    Original,
    /// The panel's preview of the version (RB-099-24): cut even when it fits one chunk, so a
    /// second first call answers from the cache and never decodes the image again.
    Preview,
    /// One region of the version at full resolution ([`slot_key`]), cut as a preview is.
    Region,
}

fn not_written(host: &mut dyn PluginHost, failure: &rb_plugin_api::Failure) -> bool {
    let code = failure.code.clone().unwrap_or_default();
    host.log("warn", &format!("image chunks not written: {code}"));
    false
}

/// Cuts `key` - a version, or a region of one - (`length` bytes of `source`, read part by part
/// with `read`) into chunk files, unless an original fits one chunk, it is cut already or
/// [`MAX_VERSIONS`] are (a region: its version is not cut - its slot is `crate::slots`'); its
/// length is written last, and only when an original's bytes have the fingerprint. Whether
/// every chunk after the first can come from the cache now; a failure is logged.
pub fn prepare(
    host: &mut dyn PluginHost,
    hash: &str,
    length: usize,
    read: &mut ReadPart<'_>,
    source: Source,
) -> bool {
    if length <= CHUNK_BYTES && source == Source::Original {
        return true;
    }
    if length == 0 {
        return false;
    }
    if !key_ok(hash) || length > MAX_BYTES {
        return false;
    }
    if cut_length(host, hash).is_some() {
        return true;
    }
    match region_of(hash) {
        Some(version) if !is_cut(host, version) => return false,
        Some(_) => {}
        None => {
            let versions = host
                .project_list(&format!("{OWN_ROOT}{CHUNKS_DIR}"))
                .map_or(0, |names| names.len());
            if versions >= MAX_VERSIONS {
                host.log(
                    "warn",
                    &format!("{MAX_VERSIONS} image versions cut; delete {OWN_ROOT}{CHUNKS_DIR}/"),
                );
                return false;
            }
        }
    }
    let mut offset = 0;
    let mut content = FNV_START;
    while offset < length {
        let part = match read(host, offset, PART_BYTES.min(length - offset)) {
            Ok(part) if !part.is_empty() => part,
            Ok(_) => return false,
            Err(failure) => return not_written(host, &failure),
        };
        content = fnv(content, &part);
        for (at, chunk) in part.chunks(CHUNK_BYTES).enumerate() {
            let name = format!("{}.b64", offset / CHUNK_BYTES + at);
            let text = STANDARD.encode(chunk);
            if let Err(failure) = host.out_write(&out_path(hash, &name), text.as_bytes()) {
                return not_written(host, &failure);
            }
        }
        offset += part.len();
    }
    if source == Source::Original && format!("{content:016x}") != hash {
        // Replaced while it was read: without its length the cut is never answered.
        host.log(
            "warn",
            "the image changed while it was cut; its chunks come from the file",
        );
        return false;
    }
    let length = length.to_string();
    if let Err(failure) = host.out_write(&out_path(hash, LENGTH_FILE), length.as_bytes()) {
        return not_written(host, &failure);
    }
    true
}

/// The chunk at `offset` of the cut `hash` (a version or a region), as far as the cache holds it.
pub fn chunk(host: &mut dyn PluginHost, hash: &str, offset: usize) -> Cached {
    if !key_ok(hash) {
        return Cached::Missing;
    }
    let Some(length) = cut_length(host, hash) else {
        return Cached::Missing;
    };
    if offset > length {
        return Cached::PastEnd;
    }
    if offset == length || offset % CHUNK_BYTES != 0 {
        return Cached::Missing;
    }
    let index = offset / CHUNK_BYTES;
    let expected = (length - offset).min(CHUNK_BYTES).div_ceil(3) * 4;
    match read(host, hash, &format!("{index}.b64")).map(String::from_utf8) {
        Some(Ok(data)) if data.len() == expected && data.bytes().all(is_base64) => Cached::Data {
            data,
            bytes: length,
        },
        _ => Cached::Missing,
    }
}

fn is_base64(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'+' | b'/' | b'=')
}

#[cfg(test)]
#[path = "cache_tests.rs"]
mod tests;
