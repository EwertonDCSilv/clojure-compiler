//! Fixture definitions for syntax-quote expansion and structural unquote.

use super::{diagnostic, reader, Fixture};

/// Appends the reviewed syntax-quote fixtures without regenerating other cases.
pub(super) fn append_to(mut cases: Vec<Fixture>) -> Vec<Fixture> {
    cases.extend([
        reader(
            "reader-macros",
            "syntax-quote",
            r##"`(a ~b)
"##,
            r##"(clojure.core/seq (clojure.core/concat (clojure.core/list (quote user/a)) (clojure.core/list b)))
"##,
        ),
        reader(
            "reader-macros",
            "syntax-quote-boundary",
            r##"`[] `{} `#{} `{:k ~v} `#{x} `^:flag x ``(~x ~~y)
"##,
            r##"(clojure.core/apply clojure.core/vector (clojure.core/seq (clojure.core/concat)))
(clojure.core/apply clojure.core/hash-map (clojure.core/seq (clojure.core/concat)))
(clojure.core/apply clojure.core/hash-set (clojure.core/seq (clojure.core/concat)))
(clojure.core/apply clojure.core/hash-map (clojure.core/seq (clojure.core/concat (clojure.core/list :k) (clojure.core/list v))))
(clojure.core/apply clojure.core/hash-set (clojure.core/seq (clojure.core/concat (clojure.core/list (quote user/x)))))
(clojure.core/with-meta (quote user/x) (clojure.core/apply clojure.core/hash-map (clojure.core/seq (clojure.core/concat (clojure.core/list :flag) (clojure.core/list (quote true))))))
(clojure.core/seq (clojure.core/concat (clojure.core/list (quote clojure.core/seq)) (clojure.core/list (clojure.core/seq (clojure.core/concat (clojure.core/list (quote clojure.core/concat)) (clojure.core/list (clojure.core/seq (clojure.core/concat (clojure.core/list (quote clojure.core/list)) (clojure.core/list (quote user/x))))) (clojure.core/list (clojure.core/seq (clojure.core/concat (clojure.core/list (quote clojure.core/list)) (clojure.core/list y)))))))))
"##,
        ),
        {
            let mut value = reader(
                "reader-macros",
                "syntax-quote-gensym",
                r##"`[x# x# y#] `[x#]
"##,
                r##"(clojure.core/apply clojure.core/vector (clojure.core/seq (clojure.core/concat (clojure.core/list (quote x__0_0__auto__)) (clojure.core/list (quote x__0_0__auto__)) (clojure.core/list (quote y__0_1__auto__)))))
(clojure.core/apply clojure.core/vector (clojure.core/seq (clojure.core/concat (clojure.core/list (quote x__0_2__auto__)))))
"##,
            );
            value.class = "expected-diff";
            value.oracle = "expected-diff";
            value.reason = "Native gensyms use deterministic source IDs and read-local ordinals; bijective JVM identity parity is covered by the dedicated reader oracle.";
            value
        },
        reader(
            "reader-macros",
            "unquote-structural",
            r##"~x ~@xs
"##,
            r##"(clojure.core/unquote x)
(clojure.core/unquote-splicing xs)
"##,
        ),
        {
            let mut value = reader(
                "reader-macros",
                "syntax-quote-source-order",
                r##"`#{a b c}
"##,
                r##"(clojure.core/apply clojure.core/hash-set (clojure.core/seq (clojure.core/concat (clojure.core/list (quote user/a)) (clojure.core/list (quote user/b)) (clojure.core/list (quote user/c)))))
"##,
            );
            value.class = "expected-diff";
            value.oracle = "expected-diff";
            value.reason = "Native sets and maps expand in source order; JVM hash traversal can change constructor argument and splice evaluation order.";
            value
        },
        diagnostic("syntax-quote-splice", "`~@xs\n", "E0026"),
        diagnostic("syntax-quote-metadata", "`^42 x\n", "E0027"),
        { let mut value = diagnostic("unquote-outside-syntax-quote", "~@x\n", "E0101"); value.reason = "Standalone unquote is read structurally and rejected by the analyzer as an unresolved call."; value },
    ]);
    for fixture in &mut cases {
        match fixture.slug {
            "syntax-quote"
            | "syntax-quote-boundary"
            | "syntax-quote-gensym"
            | "syntax-quote-source-order"
            | "unquote-structural" => {
                fixture.tracking = "specs/READER_CONTEXT_SPEC.md";
                fixture.reason = match fixture.slug {
                    "syntax-quote-boundary" => "Nested templates, collection constructors and explicit metadata match the pinned reader.",
                    "unquote-structural" => "Standalone unquote reads structurally; the analyzer rejects unsupported execution separately.",
                    _ => fixture.reason,
                };
            }
            _ => {}
        }
    }
    cases
}
