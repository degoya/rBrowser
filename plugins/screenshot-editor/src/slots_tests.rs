use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use rb_plugin_api::Failure;

use super::*;
use crate::cache::{Cached, Source, chunk, prepare};
use crate::testing::{FolderHost, host};
use crate::tools::CHUNK_BYTES;

const HASH: &str = "0123456789abcdef";

/// A host whose version `HASH` is cut (its preview).
fn cut_version() -> FolderHost {
    let mut host = host();
    host.0.project.insert(
        format!("{OWN_ROOT}{CHUNKS_DIR}/{HASH}/bytes"),
        b"1".to_vec(),
    );
    host
}

/// The panel's way: a slot claimed, `text` cut into it, the region recorded.
fn store(host: &mut FolderHost, name: &str, text: &[u8]) -> usize {
    let (key, slot) = claim(host, HASH, name).expect("a slot");
    let mut read = |_: &mut dyn PluginHost, at: usize, length: usize| -> Result<Vec<u8>, Failure> {
        Ok(text[at..at + length].to_vec())
    };
    assert!(prepare(host, &key, text.len(), &mut read, Source::Region));
    assert!(record(host, HASH, name, slot));
    slot
}

/// The second chunk of the cut of `name`, decoded: what tells two regions' cuts apart.
fn second_chunk(host: &mut FolderHost, name: &str) -> Option<Vec<u8>> {
    let key = find(host, HASH, name)?;
    match chunk(host, &key, CHUNK_BYTES) {
        Cached::Data { data, .. } => Some(STANDARD.decode(data).expect("base64")),
        _ => None,
    }
}

/// A region's cut: one chunk and `tail` bytes of `mark`.
fn text(mark: u8) -> Vec<u8> {
    vec![mark; CHUNK_BYTES + 3]
}

#[test]
fn a_region_after_every_slot_is_used_takes_the_oldest_slot() {
    // Review of RB-099-24: the plugin deletes nothing, so a full index never refused new tiles.
    let mut host = cut_version();
    let name = |at: usize| format!("{at}-0-{}-10", at + 1);
    let first = store(&mut host, &name(0), &text(1));
    for at in 1..MAX_REGIONS {
        store(&mut host, &name(at), &text(2));
    }
    let newest = store(&mut host, &name(MAX_REGIONS), &text(9));
    assert_eq!(newest, first, "the oldest slot");
    assert_eq!(
        second_chunk(&mut host, &name(MAX_REGIONS)),
        Some(vec![9; 3])
    );
    assert_eq!(find(&mut host, HASH, &name(0)), None, "the oldest is gone");
    assert!(
        find(&mut host, HASH, &name(1)).is_some(),
        "the next oldest stays"
    );
    // The one after takes the next oldest.
    store(&mut host, &name(MAX_REGIONS + 1), &text(9));
    assert_eq!(find(&mut host, HASH, &name(1)), None);
    assert!(find(&mut host, HASH, &name(MAX_REGIONS)).is_some());
}

#[test]
fn a_slot_handed_out_again_answers_nothing_until_cut_again() {
    let mut host = cut_version();
    store(&mut host, "0-0-10-10", &text(1));
    let (key, _) = claim(&mut host, HASH, "0-0-10-10").expect("again");
    assert_eq!(chunk(&mut host, &key, CHUNK_BYTES), Cached::Missing);
    assert_eq!(
        find(&mut host, HASH, "0-0-10-10"),
        None,
        "not in the index while it is cut"
    );
}

#[test]
fn no_slot_without_a_cut_version_or_for_a_name_that_is_no_region() {
    let mut bare = host();
    assert_eq!(claim(&mut bare, HASH, "0-0-10-10"), None);
    assert!(bare.0.out.is_empty(), "no version folder starts");
    let mut host = cut_version();
    for bad in ["0-0-10", "a-b-c-d", "0-0-10-10/x", "", "../0-0-1-1"] {
        assert_eq!(claim(&mut host, HASH, bad), None, "{bad}");
    }
    assert_eq!(claim(&mut host, "not-a-hash", "0-0-10-10"), None);
}

#[test]
fn an_index_line_that_does_not_read_is_left_out() {
    let mut host = cut_version();
    host.0.project.insert(
        format!("{OWN_ROOT}{}", index_path(HASH)),
        b"0 1-2-3-4\nnonsense\n999 1-1-1-1\n0 5-6-7-8\n1 x-y-z-w\n".to_vec(),
    );
    assert_eq!(
        find(&mut host, HASH, "1-2-3-4"),
        Some(cache::slot_key(HASH, 0))
    );
    assert_eq!(find(&mut host, HASH, "5-6-7-8"), None, "slot 0 is taken");
    assert_eq!(find(&mut host, HASH, "1-1-1-1"), None, "no such slot");
}
