//! Unit tests for instant_text.rs. The expected texts are the output of
//! Clojure 1.12.5 on the JVM with `TZ=UTC`.

use super::*;

#[test]
fn dates_print_as_inst_literals_around_the_epoch() {
    assert_eq!(inst_literal(0), "#inst \"1970-01-01T00:00:00.000-00:00\"");
    assert_eq!(inst_literal(-1), "#inst \"1969-12-31T23:59:59.999-00:00\"");
    assert_eq!(
        inst_literal(1_767_323_045_678),
        "#inst \"2026-01-02T03:04:05.678-00:00\""
    );
    assert_eq!(
        inst_literal(951_782_400_000),
        "#inst \"2000-02-29T00:00:00.000-00:00\""
    );
    assert_eq!(
        inst_literal(253_402_300_799_999),
        "#inst \"9999-12-31T23:59:59.999-00:00\""
    );
}

#[test]
fn dates_before_the_gregorian_cutover_are_julian() {
    assert_eq!(
        inst_literal(-12_219_292_800_000),
        "#inst \"1582-10-15T00:00:00.000-00:00\""
    );
    assert_eq!(
        inst_literal(-12_219_292_800_001),
        "#inst \"1582-10-04T23:59:59.999-00:00\""
    );
    assert_eq!(
        inst_literal(-14_830_992_000_000),
        "#inst \"1500-01-01T00:00:00.000-00:00\""
    );
    assert_eq!(
        inst_literal(-62_135_769_600_000),
        "#inst \"0001-01-01T00:00:00.000-00:00\""
    );
    // Year 0 (1 BC) prints as the year of its era.
    assert_eq!(
        inst_literal(-62_135_769_600_001),
        "#inst \"0001-12-31T23:59:59.999-00:00\""
    );
}

#[test]
fn date_strings_name_the_weekday_and_month_in_utc() {
    assert_eq!(date_string(0), "Thu Jan 01 00:00:00 UTC 1970");
    assert_eq!(date_string(-1), "Wed Dec 31 23:59:59 UTC 1969");
    assert_eq!(
        date_string(1_767_323_045_678),
        "Fri Jan 02 03:04:05 UTC 2026"
    );
    assert_eq!(
        date_string(-12_219_292_800_001),
        "Thu Oct 04 23:59:59 UTC 1582"
    );
    assert_eq!(
        date_string(-62_135_769_600_001),
        "Fri Dec 31 23:59:59 UTC 1"
    );
}

#[test]
fn timestamps_print_nine_fraction_digits() {
    assert_eq!(
        timestamp_literal(1123, 123_000_000),
        "#inst \"1970-01-01T00:00:01.123000000-00:00\""
    );
    assert_eq!(
        timestamp_literal(946_684_800_123, 123_456_789),
        "#inst \"2000-01-01T00:00:00.123456789-00:00\""
    );
}
