use std::io::Read;
use std::time::Duration;

use super::*;

/// A reader that fails the test when it is read: the declared length alone must refuse.
struct Untouched;

impl Read for Untouched {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        panic!("the body was read although its declared length was over the limit");
    }
}

/// A reader that fails after its bytes.
struct Broken;

impl Read for Broken {
    fn read(&mut self, _buffer: &mut [u8]) -> std::io::Result<usize> {
        Err(std::io::Error::other("connection reset"))
    }
}

#[test]
fn a_declared_length_over_the_limit_is_refused_before_reading() {
    assert!(matches!(
        read_bounded(Some(11), Untouched, 10),
        Err(BodyError::TooLarge)
    ));
}

#[test]
fn a_body_longer_than_declared_is_cut_and_refused() {
    let sent = vec![0_u8; 1_000];
    assert!(matches!(
        read_bounded(Some(5), &sent[..], 10),
        Err(BodyError::TooLarge)
    ));
    assert!(matches!(
        read_bounded(None, &sent[..], 10),
        Err(BodyError::TooLarge)
    ));
}

#[test]
fn a_body_at_the_limit_is_read_whole() {
    let sent: Vec<u8> = (0..10).collect();
    assert_eq!(read_bounded(Some(10), &sent[..], 10).expect("read"), sent);
    assert_eq!(read_bounded(None, &sent[..], 10).expect("read"), sent);
}

#[test]
fn a_failed_read_is_reported_as_such() {
    assert!(matches!(
        read_bounded(None, Broken, 10),
        Err(BodyError::Read(_))
    ));
}

#[test]
fn the_rules_are_https_only_and_name_only_the_product() {
    let config = https_config(Duration::from_secs(15), Duration::from_secs(30)).build();
    assert!(config.https_only());
    assert_eq!(config.max_redirects(), MAX_REDIRECTS);
    assert_eq!(config.timeout_per_read(), Some(Duration::from_secs(30)));
    assert_eq!(config.timeouts().connect, Some(Duration::from_secs(15)));
    assert_eq!(
        user_agent(),
        format!("rBrowser/{}", env!("CARGO_PKG_VERSION"))
    );
}
