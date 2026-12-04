use std::time::{Duration, UNIX_EPOCH};

use super::{epoch_millis, millis_after, millis_before};

const MAX_MILLIS: u64 = i64::MAX.unsigned_abs();
const MIN_MILLIS: u64 = i64::MIN.unsigned_abs();

#[test]
fn times_after_the_epoch_round_down_to_whole_milliseconds() {
    for (elapsed, millis) in [
        (Duration::ZERO, 0),
        (Duration::from_nanos(1), 0),
        (Duration::from_nanos(999_999), 0),
        (Duration::from_millis(1), 1),
        (Duration::from_nanos(1_999_999), 1),
        (Duration::new(1, 500_000), 1_000),
        (Duration::new(1_796_299_200, 123_456_789), 1_796_299_200_123),
    ] {
        assert_eq!(millis_after(elapsed), millis, "{elapsed:?}");
    }
}

#[test]
fn times_before_the_epoch_round_down_toward_the_past() {
    for (remaining, millis) in [
        (Duration::ZERO, 0),
        (Duration::from_nanos(1), -1),
        (Duration::from_micros(500), -1),
        (Duration::from_nanos(999_999), -1),
        (Duration::from_millis(1), -1),
        (Duration::from_nanos(1_000_001), -2),
        (Duration::from_secs(1), -1_000),
        (Duration::from_secs(11_644_473_600), -11_644_473_600_000),
    ] {
        assert_eq!(millis_before(remaining), millis, "{remaining:?}");
    }
}

#[test]
fn times_beyond_the_signed_millisecond_range_saturate() {
    let tail = Duration::from_nanos(1);
    assert_eq!(millis_after(Duration::from_millis(MAX_MILLIS)), i64::MAX);
    assert_eq!(
        millis_after(Duration::from_millis(MAX_MILLIS) + Duration::from_nanos(999_999)),
        i64::MAX
    );
    assert_eq!(
        millis_after(Duration::from_millis(MAX_MILLIS + 1)),
        i64::MAX
    );
    assert_eq!(millis_after(Duration::from_millis(u64::MAX)), i64::MAX);
    assert_eq!(millis_after(Duration::MAX), i64::MAX);
    assert_eq!(millis_before(Duration::from_millis(MAX_MILLIS)), -i64::MAX);
    assert_eq!(
        millis_before(Duration::from_millis(MAX_MILLIS) + tail),
        i64::MIN
    );
    assert_eq!(millis_before(Duration::from_millis(MIN_MILLIS)), i64::MIN);
    assert_eq!(
        millis_before(Duration::from_millis(MIN_MILLIS) + tail),
        i64::MIN
    );
    assert_eq!(millis_before(Duration::from_millis(u64::MAX)), i64::MIN);
    assert_eq!(millis_before(Duration::MAX), i64::MIN);
}

#[test]
fn system_times_read_as_whole_milliseconds_on_both_sides_of_the_epoch() {
    assert_eq!(epoch_millis(UNIX_EPOCH), 0);
    assert_eq!(epoch_millis(UNIX_EPOCH + Duration::from_micros(1_500)), 1);
    assert_eq!(epoch_millis(UNIX_EPOCH - Duration::from_micros(500)), -1);
    assert_eq!(epoch_millis(UNIX_EPOCH - Duration::from_millis(1)), -1);
    assert_eq!(epoch_millis(UNIX_EPOCH - Duration::new(0, 1_000_100)), -2);
    assert_eq!(
        epoch_millis(UNIX_EPOCH + Duration::new(910_692_730_085, 477_580_700)),
        910_692_730_085_477
    );
    assert_eq!(
        epoch_millis(UNIX_EPOCH - Duration::from_secs(11_644_473_600)),
        -11_644_473_600_000
    );
}
