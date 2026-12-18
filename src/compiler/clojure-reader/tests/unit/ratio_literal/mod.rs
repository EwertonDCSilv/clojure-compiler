//! Unit tests for ratio_literal.rs.

use super::*;

fn parts(numerator: &str, denominator: &str) -> Result<RatioParts, RatioError> {
    Ok(RatioParts {
        numerator: numerator.to_string(),
        denominator: denominator.to_string(),
    })
}

#[test]
fn ratios_keep_canonical_unreduced_parts() {
    for (tok, numerator, denominator) in [
        ("22/7", "22", "7"),
        ("-1/2", "-1", "2"),
        ("+3/4", "3", "4"),
        ("01/02", "1", "2"),
        ("4/2", "4", "2"),
        ("-0/5", "0", "5"),
        ("00/007", "0", "7"),
        (
            "123456789012345678901234567890/7",
            "123456789012345678901234567890",
            "7",
        ),
    ] {
        assert_eq!(parse_ratio(tok), parts(numerator, denominator), "{tok}");
    }
}

#[test]
fn malformed_ratios_and_zero_denominators_are_rejected() {
    for tok in [
        "1/2N", "1/-2", "1/+2", "1/", "/2", "1.5/2", "1/2/3", "1/2M", "1/0x2", "--1/2",
    ] {
        assert_eq!(parse_ratio(tok), Err(RatioError::Malformed), "{tok}");
    }
    for tok in ["1/0", "-3/00", "0/0"] {
        assert_eq!(parse_ratio(tok), Err(RatioError::ZeroDenominator), "{tok}");
    }
}
