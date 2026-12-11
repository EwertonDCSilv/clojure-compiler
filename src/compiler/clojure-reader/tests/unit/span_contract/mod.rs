//! Span contract of forms built by reader macros (#85).
//!
//! The contract is specified in `specs/READER_SPAN_SPEC.md`. The corpus test
//! checks its structural rules on every level-A fixture; the snapshot test pins
//! the exact spans of each reader macro, so any change shows up as a failure
//! that must be reviewed as a breaking change of the span contract.

use crate::{read_source, trivia, Resolver};
use clojure_syntax::{Form, SForm};
use std::path::{Path, PathBuf};

/// Returns the direct children of `form` in source order of construction.
fn children(form: &SForm) -> Vec<&SForm> {
    match &form.node {
        Form::List(items) | Form::Vector(items) | Form::Set(items) => items.iter().collect(),
        Form::Map(pairs) => pairs.iter().flat_map(|(k, v)| [k, v]).collect(),
        Form::Meta { meta, form } => vec![meta, form],
        _ => Vec::new(),
    }
}

/// Reports whether `c` is trivia that a non-empty span must not start or end with.
fn is_edge_trivia(c: char) -> bool {
    trivia::is_separator(c) || c == ';'
}

/// Checks the structural span rules for `form` inside `parent`, returning the
/// first violation found.
fn check(form: &SForm, parent: (u32, u32), text: &str) -> Result<(), String> {
    let (start, end) = (form.span.start, form.span.end);
    let shown = || format!("`{}` at {start}..{end}", form.node);
    if start > end || end as usize > text.len() {
        return Err(format!("{} lies outside the source", shown()));
    }
    if start < parent.0 || end > parent.1 {
        return Err(format!(
            "{} escapes its parent {}..{}",
            shown(),
            parent.0,
            parent.1
        ));
    }
    let slice = &text[start as usize..end as usize];
    // A character literal such as `\;` or `\,` legitimately ends in trivia.
    let last = slice
        .chars()
        .last()
        .filter(|_| !matches!(form.node, Form::Char(_)));
    if [slice.chars().next(), last]
        .into_iter()
        .flatten()
        .any(is_edge_trivia)
    {
        return Err(format!("{} starts or ends with trivia", shown()));
    }
    children(form)
        .into_iter()
        .try_for_each(|child| check(child, (start, end), text))
}

/// Lists every level-A conformance input below `dir`.
fn inputs(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("fixture directory") {
        let path = entry.expect("fixture entry").path();
        if path.is_dir() {
            inputs(&path, out);
        } else if path.file_name().is_some_and(|n| n == "input.clj") {
            out.push(path);
        }
    }
}

#[test]
fn every_level_a_fixture_keeps_spans_inside_the_file_and_their_parents() {
    let root =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../tests/conformance/level-a-syntax");
    let mut files = Vec::new();
    inputs(&root, &mut files);
    assert!(
        files.len() > 100,
        "level-A corpus not found at {}",
        root.display()
    );
    let resolver = Resolver::new("user");
    for file in files {
        let text = std::fs::read_to_string(&file).expect("UTF-8 fixture");
        let Ok(forms) = read_source(0, &text, &resolver) else {
            continue; // Error fixtures are covered by their diagnostic spans.
        };
        let whole = (0, text.len() as u32);
        if let Err(violation) = forms.iter().try_for_each(|form| check(form, whole, &text)) {
            panic!("{}: {violation}", file.display());
        }
    }
}

/// Renders `form` and its descendants, one per line, as `node start..end`.
fn snapshot(form: &SForm, depth: usize, out: &mut String) {
    let label = match &form.node {
        Form::List(_) => "list".to_string(),
        Form::Vector(_) => "vector".to_string(),
        Form::Map(_) => "map".to_string(),
        Form::Set(_) => "set".to_string(),
        Form::Meta { .. } => "meta".to_string(),
        other => other.to_string(),
    };
    let (start, end) = (form.span.start, form.span.end);
    out.push_str(&format!("{}{label} {start}..{end}\n", "  ".repeat(depth)));
    children(form)
        .into_iter()
        .for_each(|child| snapshot(child, depth + 1, out));
}

/// Reads `source` in namespace `app`, where `s` aliases `clojure.string`, and
/// renders the spans of every form.
fn spans_of(source: &str) -> String {
    let resolver = Resolver::new("app").with_alias("s", "clojure.string");
    let forms =
        crate::read_all_with_context(0, source, crate::ReaderContext::Resolved(&resolver)).unwrap();
    let mut out = String::new();
    forms.iter().for_each(|form| snapshot(form, 0, &mut out));
    out
}

/// Exact spans of every reader macro: `(source, rendered spans)`.
///
/// A change here changes the span contract; review it as a breaking change.
const SNAPSHOTS: &[(&str, &str)] = &[
    (
        "'x",
        r#"list 0..2
  quote 0..0
  x 1..2
"#,
    ),
    (
        "@x",
        r#"list 0..2
  clojure.core/deref 0..0
  x 1..2
"#,
    ),
    (
        "#'x",
        r#"list 0..3
  var 0..0
  x 2..3
"#,
    ),
    (
        "^:m x",
        r#"meta 0..5
  map 1..3
    :m 1..3
    true 1..1
  x 4..5
"#,
    ),
    (
        "^{:a 1} [y]",
        r#"meta 0..11
  map 1..7
    :a 2..4
    1 5..6
  vector 8..11
    y 9..10
"#,
    ),
    (
        "^:a ^\"T\" z",
        r#"meta 0..10
  map 1..8
    :tag 5..5
    "T" 5..8
    :a 1..3
    true 1..1
  z 9..10
"#,
    ),
    (
        "`(a ~b ~@c)",
        r#"list 0..11
  clojure.core/seq 0..0
  list 1..11
    clojure.core/concat 1..1
    list 2..3
      clojure.core/list 2..2
      list 2..3
        quote 2..2
        app/a 2..3
    list 4..6
      clojure.core/list 4..4
      b 5..6
    c 9..10
"#,
    ),
    (
        "`x#",
        r#"list 0..3
  quote 0..0
  x__0_0__auto__ 1..3
"#,
    ),
    (
        "`1",
        r#"1 0..2
"#,
    ),
    (
        "`[a]",
        r#"list 0..4
  clojure.core/apply 0..0
  clojure.core/vector 1..1
  list 1..4
    clojure.core/seq 1..1
    list 1..4
      clojure.core/concat 1..1
      list 2..3
        clojure.core/list 2..2
        list 2..3
          quote 2..2
          app/a 2..3
"#,
    ),
    (
        "`{:a b}",
        r#"list 0..7
  clojure.core/apply 0..0
  clojure.core/hash-map 1..1
  list 1..7
    clojure.core/seq 1..1
    list 1..7
      clojure.core/concat 1..1
      list 2..4
        clojure.core/list 2..2
        :a 2..4
      list 5..6
        clojure.core/list 5..5
        list 5..6
          quote 5..5
          app/b 5..6
"#,
    ),
    (
        "`#{a}",
        r#"list 0..5
  clojure.core/apply 0..0
  clojure.core/hash-set 1..1
  list 1..5
    clojure.core/seq 1..1
    list 1..5
      clojure.core/concat 1..1
      list 3..4
        clojure.core/list 3..3
        list 3..4
          quote 3..3
          app/a 3..4
"#,
    ),
    (
        "`^:m (f)",
        r#"list 0..8
  clojure.core/with-meta 0..0
  list 5..8
    clojure.core/seq 5..5
    list 5..8
      clojure.core/concat 5..5
      list 6..7
        clojure.core/list 6..6
        list 6..7
          quote 6..6
          app/f 6..7
  list 2..4
    clojure.core/apply 2..2
    clojure.core/hash-map 2..2
    list 2..4
      clojure.core/seq 2..2
      list 2..4
        clojure.core/concat 2..2
        list 2..4
          clojure.core/list 2..2
          :m 2..4
        list 2..2
          clojure.core/list 2..2
          list 2..2
            quote 2..2
            true 2..2
"#,
    ),
    (
        "#(+ % %2)",
        r#"list 0..9
  fn* 0..0
  vector 0..0
    %1 0..0
    %2 0..0
  list 1..9
    + 2..3
    %1 4..5
    %2 6..8
"#,
    ),
    (
        "#(f %&)",
        r#"list 0..7
  fn* 0..0
  vector 0..0
    & 0..0
    %& 0..0
  list 1..7
    f 2..3
    %& 4..6
"#,
    ),
    (
        "#\"re\"",
        r#"#"re" 0..5
"#,
    ),
    (
        "#_1 2",
        r#"2 4..5
"#,
    ),
    (
        "#?(:clj 1)",
        r#"1 8..9
"#,
    ),
    (
        "[#?@(:clj [1 2])]",
        r#"vector 0..17
  1 11..12
  2 13..14
"#,
    ),
    (
        "#:p{:a 1}",
        r#"map 0..9
  :p/a 4..6
  1 7..8
"#,
    ),
    (
        "#::{:b 2}",
        r#"map 0..9
  :app/b 4..6
  2 7..8
"#,
    ),
    (
        "#a.P[1]",
        r#"list 0..7
  a/->P 0..4
  list 5..6
    quote 5..5
    1 5..6
"#,
    ),
    (
        "#a.P{:x 1}",
        r#"list 0..10
  a/map->P 0..4
  list 4..10
    quote 4..4
    map 4..10
      :x 5..7
      1 8..9
"#,
    ),
    (
        "##Inf",
        r#"##Inf 0..5
"#,
    ),
    (
        "::k",
        r#":app/k 0..3
"#,
    ),
    (
        "::s/k",
        r#":clojure.string/k 0..5
"#,
    ),
    (
        "#{1}",
        r#"set 0..4
  1 2..3
"#,
    ),
    (
        "\\a",
        r#"\a 0..2
"#,
    ),
    (
        "\"s\"",
        r#""s" 0..3
"#,
    ),
    (
        "(f\n  x)",
        r#"list 0..7
  f 1..2
  x 5..6
"#,
    ),
];

#[test]
fn reader_macro_spans_match_their_snapshots() {
    for (source, expected) in SNAPSHOTS {
        assert_eq!(spans_of(source), *expected, "{source:?}");
    }
}
