//! Unit tests for instant_calendar.rs.

use super::*;

/// The epoch milliseconds of a UTC midnight in the hybrid calendar.
fn midnight(year: i64, month: i64, day: i64) -> i64 {
    LocalTimestamp {
        year,
        month,
        day,
        time_millis: 0,
        offset_minutes: 0,
    }
    .epoch_millis()
}

#[test]
fn gregorian_dates_match_the_jvm() {
    assert_eq!(midnight(1970, 1, 1), 0);
    assert_eq!(midnight(2024, 2, 29), 1_709_164_800_000);
    assert_eq!(midnight(2026, 2, 3), 1_770_076_800_000);
    assert_eq!(midnight(1582, 10, 15), -12_219_292_800_000);
}

#[test]
fn dates_before_the_cutover_are_julian() {
    assert_eq!(midnight(1582, 10, 4), -12_219_379_200_000);
    assert_eq!(midnight(1500, 2, 28), -14_825_980_800_000);
    assert_eq!(midnight(1, 1, 1), -62_135_769_600_000);
    assert_eq!(midnight(0, 1, 1), -62_167_392_000_000);
}

#[test]
fn gap_days_are_read_as_julian_dates() {
    assert_eq!(midnight(1582, 10, 10), -12_218_860_800_000);
    assert_eq!(midnight(1582, 10, 10), midnight(1582, 10, 20));
}

#[test]
fn leap_second_and_offset_shift_the_instant() {
    let leap = LocalTimestamp {
        year: 2026,
        month: 12,
        day: 31,
        time_millis: ((23 * 60 + 59) * 60 + 60) * 1000,
        offset_minutes: 0,
    };
    assert_eq!(leap.epoch_millis(), 1_798_761_600_000);
    let ahead = LocalTimestamp {
        year: 2026,
        month: 1,
        day: 1,
        time_millis: 0,
        offset_minutes: 90,
    };
    assert_eq!(ahead.epoch_millis(), 1_767_220_200_000);
}

#[test]
fn month_lengths_follow_the_gregorian_leap_rule() {
    assert!(gregorian_leap(2024) && gregorian_leap(2000) && gregorian_leap(0));
    assert!(!gregorian_leap(1900) && !gregorian_leap(1500) && !gregorian_leap(2026));
    assert_eq!(days_in_month(2, true), 29);
    assert_eq!(days_in_month(2, false), 28);
    assert_eq!(days_in_month(4, false), 30);
    assert_eq!(days_in_month(12, false), 31);
}
