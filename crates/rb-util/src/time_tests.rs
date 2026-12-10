use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::{civil_from_days, epoch_ms, now_ms};

#[test]
fn an_instant_is_its_milliseconds_since_the_epoch() {
    assert_eq!(epoch_ms(UNIX_EPOCH), 0);
    assert_eq!(epoch_ms(UNIX_EPOCH + Duration::from_millis(1_234)), 1_234);
    assert_eq!(
        epoch_ms(UNIX_EPOCH + Duration::from_secs(1_781_000_000)),
        1_781_000_000_000
    );
}

#[test]
fn an_instant_before_the_epoch_is_zero() {
    assert_eq!(epoch_ms(UNIX_EPOCH - Duration::from_secs(1)), 0);
}

#[test]
fn now_lies_between_two_readings_of_the_clock() {
    let before = epoch_ms(SystemTime::now());
    let now = now_ms();
    let after = epoch_ms(SystemTime::now());
    assert!(before <= now && now <= after, "{before} {now} {after}");
}

#[test]
fn a_day_count_is_its_civil_date() {
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(-1), (1969, 12, 31));
    assert_eq!(civil_from_days(19_782), (2024, 2, 29));
    assert_eq!(civil_from_days(20_767), (2026, 11, 10));
    assert_eq!(civil_from_days(11_016), (2000, 2, 29));
}

#[test]
fn every_day_of_four_centuries_follows_the_one_before() {
    let mut last = civil_from_days(-1);
    for days in 0..146_097 {
        let date = civil_from_days(days);
        let (_, month, day) = date;
        let next_day = (last.0, last.1, last.2 + 1);
        let next_month = (last.0, last.1 + 1, 1);
        let next_year = (last.0 + 1, 1, 1);
        assert!(
            date == next_day || date == next_month || date == next_year,
            "{last:?} -> {date:?}"
        );
        assert!((1..=12).contains(&month) && (1..=31).contains(&day));
        last = date;
    }
}
