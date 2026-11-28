//! Regex lexical fixtures and the explicit engine/validation boundary.

use super::{diagnostic, reader, Fixture};

/// Appends regex fixtures without touching unrelated generated expectations.
pub(super) fn append_to(mut cases: Vec<Fixture>) -> Vec<Fixture> {
    cases.extend([
        {
            let mut value = reader("reader-macros", "regex", "#\"a+\"\n", "#\"a+\"\n");
            value.id = "a.reader_macros.regex";
            value.area_directory = "reader-macros";
            value.area = "syntax/reader-macros";
            value.oracle = "equal";
            value.class = "spec";
            value.reason = "Opaque regex literals retain lexical pattern text.";
            value.tracking = "specs/REGEX_READER_SPEC.md";
            value
        },
        {
            let mut value = reader("reader-macros", "regex-boundary", include_str!("../../../clojure-reader/tests/fixtures/regex/valid.clj"), include_str!("../../../clojure-reader/tests/fixtures/regex/valid.expected.txt"));
            value.id = "a.reader_macros.regex_boundary";
            value.area_directory = "reader-macros";
            value.area = "syntax/reader-macros";
            value.oracle = "equal";
            value.class = "spec";
            value.reason = "Empty, escaped, Unicode and Java-specific patterns are preserved as opaque data.";
            value.tracking = "specs/REGEX_READER_SPEC.md";
            value
        },
        {
            let mut value = diagnostic("regex-error", "#\"abc\n", "E0028");
            value.id = "a.reader_macros.regex_error";
            value.area_directory = "reader-macros";
            value.area = "syntax/reader-macros";
            value.oracle = "not-applicable";
            value.class = "spec";
            value.reason = "Unterminated regex literals report the full source-byte range.";
            value.tracking = "specs/REGEX_READER_SPEC.md";
            value
        },
        {
            let mut value = diagnostic("regex-escape-error", "#\"abc\\", "E0028");
            value.id = "a.reader_macros.regex_escape_error";
            value.area_directory = "reader-macros";
            value.area = "syntax/reader-macros";
            value.oracle = "not-applicable";
            value.class = "spec";
            value.reason = "A trailing backslash cannot consume past end of source.";
            value.tracking = "specs/REGEX_READER_SPEC.md";
            value
        },
        {
            let mut value = diagnostic("regex-validation-deferred", "#\"[\"\n", "E0100");
            value.id = "a.reader_macros.regex_validation_deferred";
            value.area_directory = "reader-macros";
            value.area = "syntax/reader-macros";
            value.oracle = "expected-diff";
            value.class = "expected-diff";
            value.reason = "JVM validates closed patterns while reading; native structural reading defers validation and analysis rejects execution. The dedicated manual oracle checks the phase difference.";
            value.tracking = "specs/REGEX_READER_SPEC.md";
            value
        },
        {
            let mut value = diagnostic("regex-native-execution", "#\"\\d+\"\n", "E0100");
            value.id = "a.reader_macros.regex_native_execution";
            value.area_directory = "reader-macros";
            value.area = "syntax/reader-macros";
            value.oracle = "not-applicable";
            value.class = "spec";
            value.reason = "A typed regex cannot silently lower to a native string; engine execution is planned.";
            value.tracking = "specs/REGEX_READER_SPEC.md";
            value
        },
    ]);
    cases
}
