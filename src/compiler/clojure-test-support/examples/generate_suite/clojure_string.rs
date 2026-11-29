//! Active cases of the native, regex-free `clojure.string` namespace (issue #230).
//!
//! Expected outputs were produced by Clojure/JVM 1.12.5 from the same inputs.
//! `split` stays pending in the main inventory until a native regex engine exists.

use super::{fixture, Expected, Fixture};

/// Appends the active `clojure.string` cases.
pub(super) fn append_to(mut cases: Vec<Fixture>) -> Vec<Fixture> {
    cases.extend([
        string_case("join", "(ns c.clojure-string-join)\n(defn -main [] (println (clojure.string/join \",\" [\"a\" \"b\"]) (clojure.string/join [1 nil 2]) (clojure.string/join \"-\" [])))\n(-main)\n", "a,b 12 \n"),
        string_case("lower-case", "(ns c.clojure-string-lower-case)\n(defn -main [] (println (clojure.string/lower-case \"ABC-dé\") (clojure.string/lower-case \"\")))\n(-main)\n", "abc-dé \n"),
        string_case("replace", "(ns c.clojure-string-replace)\n(defn -main [] (println (clojure.string/replace \"aba\" \"a\" \"x\") (clojure.string/replace \"aaa\" \"aa\" \"b\") (clojure.string/replace \"abc\" \\b \\x)))\n(-main)\n", "xbx ba axc\n"),
        string_case("starts-with?", "(ns c.clojure-string-starts-with)\n(defn -main [] (println (clojure.string/starts-with? \"abc\" \"a\") (clojure.string/starts-with? \"a\" \"abc\") (clojure.string/starts-with? \"abc\" \"\")))\n(-main)\n", "true false true\n"),
        string_case("trim", "(ns c.clojure-string-trim)\n(defn -main [] (println (str \"[\" (clojure.string/trim \" a \") \"]\") (str \"[\" (clojure.string/trim \"\\t\\n\") \"]\") (str \"[\" (clojure.string/trim \"x\") \"]\")))\n(-main)\n", "[a] [] [x]\n"),
        string_case("upper-case", "(ns c.clojure-string-upper-case)\n(defn -main [] (println (clojure.string/upper-case \"abc/1\") (clojure.string/upper-case \"\")))\n(-main)\n", "ABC/1 \n"),
        string_case("ends-with?", "(ns c.clojure-string-ends-with)\n(defn -main [] (println (clojure.string/ends-with? \"pedestal\" \"stal\") (clojure.string/ends-with? \"a\" \"ba\") (clojure.string/ends-with? \"abc\" \"\")))\n(-main)\n", "true false true\n"),
        string_case("includes?", "(ns c.clojure-string-includes)\n(defn -main [] (println (clojure.string/includes? \"routing\" \"ut\") (clojure.string/includes? \"routing\" \"x\") (clojure.string/includes? \"\" \"\")))\n(-main)\n", "true false true\n"),
        string_case("index-of", "(ns c.clojure-string-index-of)\n(defn -main [] (println (clojure.string/index-of \"a/b/c\" \"/\") (clojure.string/index-of \"a/b/c\" \"/\" 2) (clojure.string/index-of \"a/b/c\" \\c) (clojure.string/index-of \"abc\" \"z\")))\n(-main)\n", "1 3 4 nil\n"),
        string_case("blank?", "(ns c.clojure-string-blank)\n(defn -main [] (println (clojure.string/blank? nil) (clojure.string/blank? \"\") (clojure.string/blank? \" \\t\\n\") (clojure.string/blank? \" x \")))\n(-main)\n", "true true true false\n"),
        string_case("triml", "(ns c.clojure-string-triml)\n(defn -main [] (println (str \"[\" (clojure.string/triml \" \\ta \") \"]\") (str \"[\" (clojure.string/triml \"\") \"]\")))\n(-main)\n", "[a ] []\n"),
        string_case("trimr", "(ns c.clojure-string-trimr)\n(defn -main [] (println (str \"[\" (clojure.string/trimr \" a\\t \") \"]\") (str \"[\" (clojure.string/trimr \"x\") \"]\")))\n(-main)\n", "[ a] [x]\n"),
    ]);
    cases
}

/// One build-run case of `clojure.string/<function>` compared with the JVM.
fn string_case(function: &'static str, input: &'static str, expected: &'static str) -> Fixture {
    let slug = function.replace('?', "_q");
    fixture(
        'C',
        "clojure-string",
        super::leak(slug.clone()),
        super::leak(format!("c.clojure_string.{slug}")),
        "stdlib/clojure-string",
        "active",
        "spec",
        "build-run",
        "equal",
        false,
        "The compiler-owned clojure.string namespace provides this regex-free function.",
        "https://github.com/EwertonDCSilv/clojure-compiler/issues/230",
        Some("clojure.string"),
        input,
        Expected::Stdout(expected),
    )
}
