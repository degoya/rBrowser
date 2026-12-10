use super::*;

#[test]
fn a_challenge_with_its_header_asks_for_a_sign_in() {
    assert!(asks_sign_in(401, |name| name == "www-authenticate"));
    assert!(asks_sign_in(407, |name| name == "proxy-authenticate"));
}

#[test]
fn a_challenge_without_its_header_or_another_status_does_not() {
    assert!(!asks_sign_in(401, |_| false));
    assert!(!asks_sign_in(401, |name| name == "proxy-authenticate"));
    assert!(!asks_sign_in(407, |name| name == "www-authenticate"));
    assert!(!asks_sign_in(403, |_| true));
    assert!(!asks_sign_in(200, |_| true));
}
