//! One region of an image at full resolution, for the panel's tiles of a large image zoomed in
//! (RB-099-24): `load` with `region` and the first answer's `hash` answers a PNG of exactly that
//! region, in chunks as the image itself. The PNG is decoded from the top (it is read in order),
//! the rows above the region skipped, its columns cut, and the decoding stops at its bottom; the
//! rest of the file is read, not decoded, to check it is the version the `hash` names. The cut
//! is cached in one of the version's region slots ([`crate::slots`]), so the same region again is
//! answered without decoding.
//!
//! Known cost: every region decodes the image from its first row, so a tile far down a long page
//! decodes most of it.

use std::cell::RefCell;
use std::io::Write;

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rb_plugin_api::{Failure, FailureKind, PluginHost};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::cache::{self, Cached};
use crate::codec::encode_failed;
use crate::encode::straight;
use crate::preview::{PREVIEW_PIXELS, PREVIEW_SIDE};
use crate::rows::{PngRows, RowSource};
use crate::stream::{RangeFile, Shared, host_failure};
use crate::tools::CHUNK_BYTES;
use crate::{PLUGIN_ID, bad_args, slots};

/// A region of the image in its own pixels: columns `left..right`, rows `top..bottom`.
#[derive(Clone, Copy, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Region {
    pub left: u32,
    pub top: u32,
    pub right: u32,
    pub bottom: u32,
}

impl Region {
    /// Its name in a version's region index (`crate::slots`).
    #[must_use]
    pub fn name(&self) -> String {
        format!("{}-{}-{}-{}", self.left, self.top, self.right, self.bottom)
    }
}

/// `region` held to the preview's limits ([`PREVIEW_SIDE`], [`PREVIEW_PIXELS`]: a canvas the
/// panel draws), before the image is read.
pub fn limits(region: Region) -> Result<(), Failure> {
    let wide = region.right.saturating_sub(region.left);
    let high = region.bottom.saturating_sub(region.top);
    if wide > PREVIEW_SIDE
        || high > PREVIEW_SIDE
        || u64::from(wide) * u64::from(high) > PREVIEW_PIXELS
    {
        return Err(Failure::coded(
            FailureKind::Limit,
            &format!("plugin.{PLUGIN_ID}.errors.region_too_large"),
        )
        .with_param("width", wide)
        .with_param("height", high)
        .with_param("max_side", PREVIEW_SIDE)
        .with_param("max_pixels", PREVIEW_PIXELS));
    }
    Ok(())
}

/// `region` held to the preview's limits and to a `width` x `height` image.
pub fn check(region: Region, width: u32, height: u32) -> Result<(), Failure> {
    limits(region)?;
    let wide = region.right.saturating_sub(region.left);
    let high = region.bottom.saturating_sub(region.top);
    if wide == 0 || high == 0 || region.right > width || region.bottom > height {
        return Err(Failure::coded(
            FailureKind::BadData,
            &format!("plugin.{PLUGIN_ID}.errors.region_outside"),
        )
        .with_param("left", region.left)
        .with_param("top", region.top)
        .with_param("right", region.right)
        .with_param("bottom", region.bottom)
        .with_param("width", width)
        .with_param("height", height));
    }
    Ok(())
}

fn write_failed(error: &std::io::Error) -> Failure {
    host_failure(error).unwrap_or_else(encode_failed)
}

/// The rows of `source` within `region` (checked against its size) as a PNG written to `out`;
/// no row below the region is decoded.
pub fn cut(source: &mut dyn RowSource, region: Region, out: impl Write) -> Result<(), Failure> {
    let (width, height) = source.size();
    check(region, width, height)?;
    let opaque = source.opaque();
    let (wide, high) = (region.right - region.left, region.bottom - region.top);
    let mut encoder = png::Encoder::new(out, wide, high);
    encoder.set_color(if opaque {
        png::ColorType::Rgb
    } else {
        png::ColorType::Rgba
    });
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_compression(png::Compression::Fast);
    let mut writer = encoder.write_header().map_err(|_| encode_failed())?;
    let mut stream = writer.stream_writer().map_err(|_| encode_failed())?;
    let mut row = vec![0u8; width as usize * 4];
    for _ in 0..region.top {
        source.next_row(&mut row)?;
    }
    let columns = region.left as usize * 4..region.right as usize * 4;
    let mut line = Vec::with_capacity(wide as usize * 4);
    for _ in 0..high {
        source.next_row(&mut row)?;
        line.clear();
        straight(&row[columns.clone()], opaque, &mut line);
        stream
            .write_all(&line)
            .map_err(|error| write_failed(&error))?;
    }
    stream.finish().map_err(|_| encode_failed())?;
    writer.finish().map_err(|_| encode_failed())
}

/// The cut of `region` of the PNG `image`, and the fingerprint of the file it was cut from
/// (`None` when it was not read in order).
fn encode(
    host: &mut dyn PluginHost,
    image: &str,
    region: Region,
) -> Result<(Vec<u8>, Option<String>), Failure> {
    let shared: Shared<'_> = RefCell::new(host);
    let mut file = RangeFile::open(&shared, image)?;
    let mut png = Vec::new();
    {
        let mut rows = PngRows::new(&mut file)?;
        cut(&mut rows, region, &mut png)?;
    }
    let hash = file.finish_hash()?;
    Ok((png, hash))
}

fn answer(
    image: &str,
    region: Region,
    hash: &str,
    offset: usize,
    bytes: usize,
    data: String,
) -> String {
    let end = (offset + CHUNK_BYTES).min(bytes);
    json!({
        "image": image,
        "region": region,
        "width": region.right - region.left,
        "height": region.bottom - region.top,
        "bytes": bytes,
        "offset": offset,
        "next": if end < bytes { json!(end) } else { Value::Null },
        "hash": hash,
        "data": data,
    })
    .to_string()
}

/// The chunk at `offset` of `region` of `image` at the version `hash`: from the cache when it
/// is cut, else (at offset 0) cut from the file - which must still be that version.
pub fn load(
    host: &mut dyn PluginHost,
    image: &str,
    hash: &str,
    region: Region,
    offset: usize,
) -> Result<String, Failure> {
    if !cache::hash_ok(hash) {
        return Err(bad_args("hash"));
    }
    limits(region)?;
    let name = region.name();
    if let Some(key) = slots::find(host, hash, &name) {
        match cache::chunk(host, &key, offset) {
            Cached::Data { data, bytes } => {
                return Ok(answer(image, region, hash, offset, bytes, data));
            }
            Cached::PastEnd => return Err(bad_args("offset")),
            Cached::Missing => {}
        }
    }
    // A later chunk of a region not cut cannot come without decoding it all again.
    if offset != 0 {
        return Err(crate::tools::preview_unavailable());
    }
    let (png, made_from) = encode(host, image, region)?;
    if made_from.as_deref() != Some(hash) {
        return Err(crate::tools::changed());
    }
    let mut read = |_: &mut dyn PluginHost, at: usize, length: usize| -> Result<Vec<u8>, Failure> {
        Ok(png[at..at + length].to_vec())
    };
    // Cut into a slot (the oldest when all hold one), recorded once the cut is complete.
    let cached = slots::claim(host, hash, &name).is_some_and(|(key, slot)| {
        cache::prepare(host, &key, png.len(), &mut read, cache::Source::Region)
            && slots::record(host, hash, &name, slot)
    });
    if !cached && png.len() > CHUNK_BYTES {
        return Err(crate::tools::preview_unavailable());
    }
    let end = CHUNK_BYTES.min(png.len());
    Ok(answer(
        image,
        region,
        hash,
        0,
        png.len(),
        STANDARD.encode(&png[..end]),
    ))
}

#[cfg(test)]
#[path = "region_tests.rs"]
mod tests;
