//! Large images through the tools (RB-099-24): an original over one read, a long page shown as
//! its preview, an image over the capture's limits.

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rb_plugin_api::MAX_IO_BYTES;
use serde_json::{Value, json};

use super::*;
use crate::testing::{FolderHost, header_only, host, png};

const SHOT: &str = ".rbrowser/out/screenshots/2026-11-26_09-00-00/long.png";
const EDITED: &str = "screenshots/2026-11-26_09-00-00/long.edited.png";

fn answer(text: &str) -> Value {
    serde_json::from_str(text).expect("answer")
}

/// Noise: a PNG that does not compress, over one read of 8 MiB.
fn over_one_read() -> Vec<u8> {
    // RGB noise of 9 MB: over 8 MiB however the constant alpha compresses.
    let bytes = png(2000, 1500, crate::testing::noise);
    assert!(bytes.len() > MAX_IO_BYTES, "{}", bytes.len());
    bytes
}

/// The panel's loop: every chunk of the first answer's version.
fn load_all(host: &mut FolderHost, image: &str) -> (Value, Vec<u8>) {
    let first = answer(&load(host, &json!({ "image": image }).to_string()).expect("first"));
    let hash = first["hash"].as_str().expect("hash").to_owned();
    let mut bytes = STANDARD
        .decode(first["data"].as_str().expect("data"))
        .expect("base64");
    let mut next = first["next"].as_u64();
    while let Some(offset) = next {
        let args = json!({ "image": image, "offset": offset, "hash": hash });
        let reply = answer(&load(host, &args.to_string()).expect("chunk"));
        assert!(reply.to_string().len() <= ANSWER_BYTES);
        bytes.extend(
            STANDARD
                .decode(reply["data"].as_str().expect("data"))
                .expect("base64"),
        );
        next = reply["next"].as_u64();
    }
    (first, bytes)
}

#[test]
fn an_image_over_one_read_is_annotated_redacted_and_saved_at_its_size() {
    let original = over_one_read();
    let mut host = host().file(SHOT, &original);
    let annotations = json!([
        { "type": "arrow", "x1": 100, "y1": 100, "x2": 900, "y2": 1300, "color": "#e53935", "width": 6 },
        { "type": "text", "x": 40, "y": 700, "text": "Here", "color": "#000000", "size": 48 },
        { "type": "redact", "x": 200, "y": 650, "w": 600, "h": 300, "mode": "blur", "block": 16 }
    ]);
    let args = json!({ "image": SHOT, "annotations": annotations });
    let reply = answer(&annotate(&mut host, &args.to_string()).expect("annotate"));
    assert_eq!(
        (reply["width"].as_u64(), reply["height"].as_u64()),
        (Some(2000), Some(1500))
    );
    let written = &host.0.out[EDITED];
    assert_eq!(reply["bytes"].as_u64(), Some(written.len() as u64));
    // The same pixels the whole image renders, within a step of anti-aliasing at band edges.
    let mut list: Vec<crate::model::Annotation> =
        serde_json::from_value(annotations).expect("annotations");
    crate::model::validate(&mut list).expect("valid");
    let whole = crate::render::render(codec::decode(&original).expect("decode"), &list)
        .expect("render")
        .take_demultiplied();
    let saved = image::load_from_memory(written).expect("png").into_rgba8();
    assert_eq!(saved.dimensions(), (2000, 1500));
    crate::band::tests::assert_close(saved.as_raw(), &whole, "saved");
    // Read in ranges, never whole.
    assert!(host.0.ranges.len() > 2);
    assert!(host.0.staged.is_none(), "committed");
}

#[test]
fn an_image_over_one_read_loads_in_chunks_that_add_up_to_it() {
    let original = over_one_read();
    let mut host = host().file(SHOT, &original);
    let (first, bytes) = load_all(&mut host, SHOT);
    assert_eq!(first["scale"], 1);
    assert_eq!(first["bytes"].as_u64(), Some(original.len() as u64));
    assert_eq!(bytes, original);
}

#[test]
fn a_page_longer_than_a_canvas_loads_as_its_preview() {
    // 20000 rows: over 16384, so the panel gets every second row and column, averaged.
    let long = png(6, 20_000, |x, y| [(x * 40) as u8, (y % 256) as u8, 9, 255]);
    let mut host = host().file(SHOT, &long);
    let (first, bytes) = load_all(&mut host, SHOT);
    assert_eq!(first["scale"], 2);
    assert_eq!(
        (first["width"].as_u64(), first["height"].as_u64()),
        (Some(6), Some(20_000))
    );
    let preview = image::load_from_memory(&bytes).expect("png").into_rgba8();
    assert_eq!(preview.dimensions(), (3, 10_000));
    // Columns 0-1, rows 0-1: red (0 + 40) / 2, green (0 + 1) / 2 rounded.
    assert_eq!(preview.get_pixel(0, 0).0, [20, 1, 9, 255]);
    // The file itself is saved at its own size.
    let args = json!({ "image": SHOT, "annotations": [{ "type": "marker", "x": 3, "y": 19_990, "number": 1, "color": "#000000", "size": 8 }] });
    let reply = answer(&annotate(&mut host, &args.to_string()).expect("annotate"));
    assert_eq!(
        (reply["width"].as_u64(), reply["height"].as_u64()),
        (Some(6), Some(20_000))
    );
}

#[test]
fn an_image_over_the_capture_limits_names_them_on_load_and_save() {
    for (width, height) in [(1, 65_536), (16_385, 16_384)] {
        let mut host = host().file(SHOT, &header_only(width, height));
        let refused =
            load(&mut host, &json!({ "image": SHOT }).to_string()).expect_err("over the limit");
        assert_eq!(
            refused.code(),
            Some("plugin.screenshot-editor.errors.image_too_large")
        );
        assert_eq!(refused.param("max_side"), Some("65535"));
        assert_eq!(refused.param("max_pixels"), Some("268435456"));
        let args = json!({ "image": SHOT, "annotations": [] });
        let refused = annotate(&mut host, &args.to_string()).expect_err("over the limit");
        assert_eq!(
            refused.code(),
            Some("plugin.screenshot-editor.errors.image_too_large")
        );
        assert!(host.0.out.is_empty(), "nothing written");
    }
}

#[test]
fn a_failed_render_leaves_no_edited_file() {
    // Half of a PNG: the rows run out while the edited file is being written.
    let mut broken = png(64, 64, |x, y| {
        [((x * 7) ^ (y * 13)) as u8, (x * y) as u8, y as u8, 255]
    });
    broken.truncate(broken.len() / 2);
    let mut host = host().file(SHOT, &broken);
    let args = json!({ "image": SHOT, "annotations": [] });
    assert!(annotate(&mut host, &args.to_string()).is_err());
    host.0.end_call();
    assert!(host.0.out.is_empty(), "{:?}", host.0.out.keys());
}

/// The fingerprint `load` names a version by.
fn fingerprint(bytes: &[u8]) -> String {
    format!("{:016x}", cache::fnv(cache::FNV_START, bytes))
}

fn cut(host: &FolderHost, hash: &str) -> bool {
    host.0
        .out
        .contains_key(&format!("{}/{hash}/bytes", cache::CHUNKS_DIR))
}

#[test]
fn a_file_replaced_while_it_is_read_is_answered_and_cut_as_one_version() {
    // Review of RB-099-24: the fingerprint, the answer's data and the cut all of one version.
    let old = png(200, 200, crate::testing::noise);
    let new = png(200, 200, |x, y| crate::testing::noise(y, x));
    assert!(old.len() > CHUNK_BYTES);
    // Replaced after the read that fingerprints it, before the cut reads it again.
    let mut host = host().file(SHOT, &old).swap(1, SHOT, &new);
    let first = answer(&load(&mut host, &json!({ "image": SHOT }).to_string()).expect("first"));
    let hash = fingerprint(&old);
    assert_eq!(first["hash"], hash.as_str());
    let data = STANDARD
        .decode(first["data"].as_str().expect("data"))
        .expect("base64");
    assert_eq!(data, old[..CHUNK_BYTES]);
    assert!(
        !cut(&host, &hash),
        "the new bytes are not cut under the old name"
    );
    // A later chunk names the old version: the file it comes from says it changed.
    let args = json!({ "image": SHOT, "offset": CHUNK_BYTES, "hash": hash });
    let later = answer(&load(&mut host, &args.to_string()).expect("chunk"));
    assert_eq!(later["hash"], fingerprint(&new).as_str());
}

#[test]
fn a_long_page_replaced_while_its_preview_is_made_says_so() {
    let old = png(6, 20_000, |x, y| [(x * 40) as u8, (y % 256) as u8, 9, 255]);
    let new = png(6, 20_000, |x, y| [(x * 40) as u8, 9, (y % 256) as u8, 255]);
    let mut host = host().file(SHOT, &old).swap(1, SHOT, &new);
    let refused = load(&mut host, &json!({ "image": SHOT }).to_string()).expect_err("changed");
    assert_eq!(
        refused.code(),
        Some("plugin.screenshot-editor.panel.changed")
    );
    assert!(!cut(&host, &fingerprint(&old)));
    assert!(!cut(&host, &fingerprint(&new)));
}

#[test]
fn a_preview_cut_once_is_never_made_again() {
    let long = png(6, 20_000, |x, y| [(x * 40) as u8, (y % 256) as u8, 9, 255]);
    let mut host = host().file(SHOT, &long);
    let args = json!({ "image": SHOT }).to_string();
    let first = answer(&load(&mut host, &args).expect("first"));
    assert!(
        cut(&host, &fingerprint(&long)),
        "cut, though it may fit one chunk"
    );
    // Each decode reads the file in ranges; the fingerprint alone is one read of this file.
    let before = host.0.ranges.len();
    let again = answer(&load(&mut host, &args).expect("again"));
    assert_eq!(
        host.0.ranges.len() - before,
        1,
        "fingerprinted, not decoded"
    );
    assert_eq!(again["data"], first["data"]);
    assert_eq!(again["scale"], 2);
    let before = host.0.ranges.len();
    let hash = first["hash"].as_str().expect("hash");
    let refetch = json!({ "image": SHOT, "offset": 0, "hash": hash }).to_string();
    answer(&load(&mut host, &refetch).expect("refetch"));
    assert_eq!(host.0.ranges.len(), before, "from the cache alone");
}

/// A page over 16384 rows (so previewed), of noise that does not compress.
fn noisy_page() -> Vec<u8> {
    png(64, 16_500, crate::testing::noise)
}

/// Every chunk of `region` of `image` at the version `hash`.
fn load_region(host: &mut FolderHost, hash: &str, region: Value) -> (Value, Vec<u8>) {
    let ask = json!({ "image": SHOT, "hash": hash, "region": region });
    let first = answer(&load(host, &ask.to_string()).expect("region"));
    let mut bytes = STANDARD
        .decode(first["data"].as_str().expect("data"))
        .expect("base64");
    let mut next = first["next"].as_u64();
    while let Some(offset) = next {
        let mut args = ask.clone();
        args["offset"] = json!(offset);
        let reply = answer(&load(host, &args.to_string()).expect("chunk"));
        assert!(reply.to_string().len() <= ANSWER_BYTES);
        assert_eq!(reply["hash"], hash);
        bytes.extend(
            STANDARD
                .decode(reply["data"].as_str().expect("data"))
                .expect("base64"),
        );
        next = reply["next"].as_u64();
    }
    (first, bytes)
}

#[test]
fn a_previewed_image_names_its_regions_and_a_region_is_the_same_cut_of_the_whole() {
    let page = noisy_page();
    let mut host = host().file(SHOT, &page);
    let first = answer(&load(&mut host, &json!({ "image": SHOT }).to_string()).expect("first"));
    assert_eq!(first["scale"], 2);
    assert_eq!(first["regions"], true);
    let hash = first["hash"].as_str().expect("hash").to_owned();
    let region = json!({ "left": 10, "top": 15_000, "right": 60, "bottom": 15_400 });
    let (reply, bytes) = load_region(&mut host, &hash, region.clone());
    assert_eq!(reply["region"], region);
    assert!(reply["next"].is_u64(), "more than one chunk");
    let cut = image::load_from_memory(&bytes).expect("png").into_rgba8();
    let whole = image::load_from_memory(&page).expect("png").into_rgba8();
    assert_eq!(cut.dimensions(), (50, 400));
    for (x, y, pixel) in cut.enumerate_pixels() {
        assert_eq!(pixel, whole.get_pixel(x + 10, y + 15_000), "{x}, {y}");
    }
    // An image the panel shows as it is names none.
    let mut small = host_with_small();
    let plain = answer(&load(&mut small, &json!({ "image": SHOT }).to_string()).expect("plain"));
    assert_eq!(plain["scale"], 1);
    assert!(plain.get("regions").is_none());
}

fn host_with_small() -> FolderHost {
    host().file(SHOT, &png(20, 10, crate::testing::noise))
}

#[test]
fn the_same_region_again_comes_from_the_cache_without_decoding() {
    let page = noisy_page();
    let mut host = host().file(SHOT, &page);
    let first = answer(&load(&mut host, &json!({ "image": SHOT }).to_string()).expect("first"));
    let hash = first["hash"].as_str().expect("hash").to_owned();
    let region = json!({ "left": 0, "top": 100, "right": 64, "bottom": 500 });
    let (_, once) = load_region(&mut host, &hash, region.clone());
    let slot = format!("{}/{hash}/regions/0/bytes", cache::CHUNKS_DIR);
    assert!(host.0.out.contains_key(&slot), "cut beside the preview");
    let index = format!("{}/{hash}/regions/index", cache::CHUNKS_DIR);
    assert_eq!(host.0.out[&index], b"0 0-100-64-500\n");
    assert!(cut(&host, &hash), "the preview's cut is its own");
    let before = host.0.ranges.len();
    let (_, again) = load_region(&mut host, &hash, region);
    assert_eq!(host.0.ranges.len(), before, "not read, not decoded");
    assert_eq!(again, once);
}

#[test]
fn a_region_of_a_replaced_file_says_it_changed() {
    let page = noisy_page();
    let mut host = host().file(SHOT, &page);
    let first = answer(&load(&mut host, &json!({ "image": SHOT }).to_string()).expect("first"));
    let hash = first["hash"].as_str().expect("hash").to_owned();
    host.0.project.insert(
        SHOT.to_owned(),
        png(64, 16_500, |x, y| crate::testing::noise(y, x)),
    );
    let ask = json!({ "image": SHOT, "hash": hash, "region": { "left": 0, "top": 0, "right": 64, "bottom": 64 } });
    let refused = load(&mut host, &ask.to_string()).expect_err("changed");
    assert_eq!(
        refused.code(),
        Some("plugin.screenshot-editor.panel.changed")
    );
    assert!(
        !host.0.out.keys().any(|path| path.contains("/regions/")),
        "nothing cut under the old version"
    );
}

#[test]
fn a_region_outside_the_image_over_the_limits_or_without_its_hash_is_refused() {
    let page = noisy_page();
    let mut host = host().file(SHOT, &page);
    let first = answer(&load(&mut host, &json!({ "image": SHOT }).to_string()).expect("first"));
    let hash = first["hash"].as_str().expect("hash").to_owned();
    let refuse = |host: &mut FolderHost, args: Value| {
        load(host, &args.to_string())
            .expect_err("refused")
            .code()
            .map(str::to_owned)
    };
    let region = |left: u32, top: u32, right: u32, bottom: u32| json!({ "left": left, "top": top, "right": right, "bottom": bottom });
    for outside in [
        region(0, 0, 65, 10),
        region(0, 16_000, 10, 16_501),
        region(5, 5, 5, 9),
    ] {
        assert_eq!(
            refuse(
                &mut host,
                json!({ "image": SHOT, "hash": hash, "region": outside })
            )
            .as_deref(),
            Some("plugin.screenshot-editor.errors.region_outside")
        );
    }
    let before = host.0.ranges.len();
    assert_eq!(
        refuse(
            &mut host,
            json!({ "image": SHOT, "hash": hash, "region": region(0, 0, 10, 16_385) })
        )
        .as_deref(),
        Some("plugin.screenshot-editor.errors.region_too_large")
    );
    assert_eq!(
        host.0.ranges.len(),
        before,
        "refused before the file is read"
    );
    let bad_args = Some("plugin.screenshot-editor.errors.bad_args");
    for args in [
        json!({ "image": SHOT, "region": region(0, 0, 10, 10) }),
        json!({ "image": SHOT, "hash": "not-a-hash", "region": region(0, 0, 10, 10) }),
        json!({ "image": SHOT, "hash": hash, "region": { "left": 0, "top": 0, "right": 10 } }),
        json!({ "image": SHOT, "hash": hash, "region": { "left": 0, "top": 0, "right": 10, "bottom": 10, "scale": 2 } }),
        json!({ "image": SHOT, "hash": hash, "tile": 1 }),
    ] {
        assert_eq!(
            refuse(&mut host, args.clone()).as_deref(),
            bad_args,
            "{args}"
        );
    }
}
