//! The text of `java.util.Date` and `java.sql.Timestamp` host objects in the
//! bootstrap interpreter (#1280).
//!
//! The compiled core builds a Date as a host object whose slot 0 holds epoch
//! milliseconds, and a Timestamp with slots `[millis nanos]`. This module
//! renders them as the native runtime does (`write_instant` in
//! `runtime/98_host_objects.c`): the `#inst "yyyy-MM-ddTHH:mm:ss.SSS-00:00"`
//! literal for `pr`, nine fraction digits for a Timestamp as its print-method
//! writes them, and `Date.toString`'s `EEE MMM dd HH:mm:ss UTC yyyy` for
//! `str`. Dates use the hybrid calendar of `java.util.GregorianCalendar`,
//! Gregorian from 1582-10-15 and Julian before it, always in UTC, and print
//! the year of the era, so year 0 prints as 0001.

/// Fixed date (day 1 is proleptic Gregorian 0001-01-01) of the Unix epoch.
const UNIX_EPOCH_FIXED: i64 = 719_163;

/// Fixed date of 1582-10-15, the first Gregorian day of GregorianCalendar.
const GREGORIAN_CUTOVER_FIXED: i64 = 577_736;

/// Milliseconds in a day.
const DAY_MILLIS: i64 = 86_400_000;

/// A civil date with an astronomical year (year 0 is 1 BC).
#[derive(Debug, PartialEq)]
struct CivilDate {
    year: i64,
    month: i64,
    day: i64,
}

/// The month and day of the day `day_of_year` days after March 1st,
/// as H. Hinnant's `civil_from_days` counts them; the bool says whether the
/// month is January or February of the following year.
fn month_day(day_of_year: i64) -> (i64, i64, bool) {
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    (month, day, month <= 2)
}

/// The Gregorian date `shifted` days after 0000-03-01, with 400-year cycles
/// of 146097 days.
fn gregorian_date(shifted: i64) -> CivilDate {
    let era = shifted.div_euclid(146_097);
    let doe = shifted - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let (month, day, next_year) = month_day(doe - (365 * yoe + yoe / 4 - yoe / 100));
    CivilDate {
        year: yoe + era * 400 + i64::from(next_year),
        month,
        day,
    }
}

/// The Julian date `shifted` days after Julian 0000-03-01: the same
/// algorithm with 4-year cycles of 1461 days and no century rule.
fn julian_date(shifted: i64) -> CivilDate {
    let era = shifted.div_euclid(1461);
    let doe = shifted - era * 1461;
    let yoe = (doe - doe / 1460) / 365;
    let (month, day, next_year) = month_day(doe - 365 * yoe);
    CivilDate {
        year: yoe + era * 4 + i64::from(next_year),
        month,
        day,
    }
}

/// The date of fixed date `fixed` in the hybrid calendar. Gregorian
/// 0000-03-01 is fixed date -305 and Julian 0000-03-01 is fixed date -307.
fn date_of(fixed: i64) -> CivilDate {
    if fixed >= GREGORIAN_CUTOVER_FIXED {
        gregorian_date(fixed + 305)
    } else {
        julian_date(fixed + 307)
    }
}

/// The fields of the instant at epoch milliseconds `millis` in UTC: its
/// fixed date, its civil date and the milliseconds into that day.
fn split(millis: i64) -> (i64, CivilDate, i64) {
    let days = millis.div_euclid(DAY_MILLIS);
    let fixed = days + UNIX_EPOCH_FIXED;
    (fixed, date_of(fixed), millis - days * DAY_MILLIS)
}

/// The `yyyy-MM-ddTHH:mm:ss` text of `date` and `ms` into its day, with the
/// year of the era.
fn date_time(date: &CivilDate, ms: i64) -> String {
    let year = if date.year > 0 {
        date.year
    } else {
        1 - date.year
    };
    format!(
        "{year:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
        date.month,
        date.day,
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60
    )
}

/// The `#inst` literal of a Date at epoch milliseconds `millis`.
pub(crate) fn inst_literal(millis: i64) -> String {
    let (_, date, ms) = split(millis);
    format!("#inst \"{}.{:03}-00:00\"", date_time(&date, ms), ms % 1000)
}

/// The `#inst` literal of a Timestamp at epoch milliseconds `millis` whose
/// second holds `nanos` nanoseconds, with nine fraction digits.
pub(crate) fn timestamp_literal(millis: i64, nanos: i64) -> String {
    let (_, date, ms) = split(millis);
    format!("#inst \"{}.{nanos:09}-00:00\"", date_time(&date, ms))
}

/// `Date.toString` of the instant at epoch milliseconds `millis`, in UTC.
pub(crate) fn date_string(millis: i64) -> String {
    const WEEKDAYS: [&str; 7] = ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"];
    const MONTHS: [&str; 12] = [
        "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
    ];
    let (fixed, date, ms) = split(millis);
    let year = if date.year > 0 {
        date.year
    } else {
        1 - date.year
    };
    // INVARIANT: rem_euclid(7) is in 0..7 and a civil month in 1..=12.
    // Fixed date 1 is a Monday; the week does not depend on the calendar.
    let weekday = WEEKDAYS[fixed.rem_euclid(7) as usize];
    let month = MONTHS[(date.month - 1) as usize];
    format!(
        "{weekday} {month} {:02} {:02}:{:02}:{:02} UTC {year}",
        date.day,
        ms / 3_600_000,
        ms / 60_000 % 60,
        ms / 1000 % 60
    )
}

#[cfg(test)]
#[path = "../tests/unit/instant_text/mod.rs"]
mod tests;
