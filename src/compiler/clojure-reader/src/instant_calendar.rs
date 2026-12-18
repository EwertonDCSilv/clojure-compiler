//! The calendar arithmetic of `#inst` literals (#90).
//!
//! Clojure 1.12.5 builds an instant with a lenient `java.util.GregorianCalendar`:
//! dates from 1582-10-15 on follow the Gregorian calendar and earlier dates
//! the Julian one, with astronomical year numbering (year 0 is 1 BC). This
//! module converts the validated fields of a timestamp to milliseconds since
//! the Unix epoch with the same rules, so `inst-ms` agrees with the JVM even
//! before the cutover. It is pure arithmetic over `i64` and never fails for
//! the four-digit years the `#inst` grammar admits.
//!
//! Day numbers are "fixed dates" (Reingold and Dershowitz, *Calendrical
//! Calculations*): day 1 is Monday, January 1 of year 1 in the proleptic
//! Gregorian calendar.

/// Milliseconds in one day.
const DAY_MILLIS: i64 = 86_400_000;

/// Fixed date of 1970-01-01, the Unix epoch.
const UNIX_EPOCH_FIXED: i64 = 719_163;

/// Fixed date of 1582-10-15, the first Gregorian day of `GregorianCalendar`.
const GREGORIAN_CUTOVER_FIXED: i64 = 577_736;

/// The validated fields of a timestamp, read in the zone given by its offset.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct LocalTimestamp {
    /// Year, `0..=9999`.
    pub(crate) year: i64,
    /// Month, `1..=12`.
    pub(crate) month: i64,
    /// Day of the month, valid for `month` in the Gregorian leap-year rule.
    pub(crate) day: i64,
    /// Milliseconds since local midnight, up to one second past the day when
    /// the seconds field is 60.
    pub(crate) time_millis: i64,
    /// Offset of the local zone from UTC in minutes, `-1439..=1439`.
    pub(crate) offset_minutes: i64,
}

impl LocalTimestamp {
    /// Milliseconds since the Unix epoch, as `GregorianCalendar.getTime`
    /// computes them for these fields: the overflow of a leap second moves to
    /// the next day before the calendar of the date is chosen.
    pub(crate) fn epoch_millis(&self) -> i64 {
        let extra_days = self.time_millis.div_euclid(DAY_MILLIS);
        let time = self.time_millis.rem_euclid(DAY_MILLIS);
        let fixed = hybrid_fixed(self.year, self.month, self.day) + extra_days;
        (fixed - UNIX_EPOCH_FIXED) * DAY_MILLIS + time - self.offset_minutes * 60_000
    }
}

/// Fixed date of `year-month-day` in the hybrid calendar: the Gregorian date
/// when it falls on or after the cutover, otherwise the Julian date. A day in
/// the ten-day gap (1582-10-05 to 1582-10-14) is read as Julian, as lenient
/// `GregorianCalendar` does, so it lands ten days later.
pub(crate) fn hybrid_fixed(year: i64, month: i64, day: i64) -> i64 {
    let gregorian = gregorian_fixed(year, month, day);
    if gregorian >= GREGORIAN_CUTOVER_FIXED {
        gregorian
    } else {
        julian_fixed(year, month, day)
    }
}

/// Fixed date of a proleptic Gregorian date.
pub(crate) fn gregorian_fixed(year: i64, month: i64, day: i64) -> i64 {
    let prior = year - 1;
    365 * prior + prior.div_euclid(4) - prior.div_euclid(100)
        + prior.div_euclid(400)
        + days_before_month(month, gregorian_leap(year))
        + day
}

/// Fixed date of a proleptic Julian date; Julian 0001-01-03 is Gregorian
/// 0001-01-01.
pub(crate) fn julian_fixed(year: i64, month: i64, day: i64) -> i64 {
    let prior = year - 1;
    365 * prior + prior.div_euclid(4) + days_before_month(month, year.rem_euclid(4) == 0) + day - 2
}

/// Whether `year` is a leap year in the Gregorian calendar, the rule
/// `clojure.instant` validates days with.
pub(crate) fn gregorian_leap(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

/// Days in `month` of a year that is a leap year when `leap` holds.
pub(crate) fn days_in_month(month: i64, leap: bool) -> i64 {
    match month {
        2 if leap => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Days of the year before the first day of `month`.
fn days_before_month(month: i64, leap: bool) -> i64 {
    let before = (367 * month - 362).div_euclid(12);
    match month {
        1 | 2 => before,
        _ if leap => before - 1,
        _ => before - 2,
    }
}

#[cfg(test)]
#[path = "../tests/unit/instant_calendar/mod.rs"]
mod tests;
