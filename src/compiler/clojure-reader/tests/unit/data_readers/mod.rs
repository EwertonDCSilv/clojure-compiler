//! Unit tests for data_readers.rs.

use super::*;
use crate::{read_source, read_source_with, Resolver};
use clojure_span::Spanned;
use clojure_syntax::Form;

/// Data readers that wrap `#app/... value` as `[tag value]`, fail for
/// `app/fail`, and leave every other tag unknown; they record each call's tag
/// and the span of its literal.
#[derive(Default)]
struct Pairs {
    calls: Vec<(String, u32, u32)>,
}

impl DataReaders for Pairs {
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        span: Span,
    ) -> Option<Result<SForm, Diagnostic>> {
        if tag.ns.as_deref() != Some("app") {
            return None;
        }
        self.calls.push((tag.to_string(), span.start, span.end));
        if tag.name == "fail" {
            return Some(Err(Diagnostic::error("E0047", "falhou").with_span(span)));
        }
        let symbol = Spanned::new(Form::Symbol(tag.clone()), span);
        Some(Ok(Spanned::new(Form::Vector(vec![symbol, value]), span)))
    }
}

/// Reads `source` in namespace `user` with `readers`, printing each form.
fn read_with(source: &str, readers: &mut Pairs) -> Result<Vec<String>, String> {
    let forms = read_source_with(0, source, &Resolver::new("user"), readers)
        .map_err(|errors| errors.items[0].code.to_string())?;
    Ok(forms.iter().map(|form| form.node.to_string()).collect())
}

#[test]
fn a_data_reader_replaces_the_literal_innermost_first() {
    let mut readers = Pairs::default();
    let forms = read_with("[1 #app/id {:k #app/x 2}]", &mut readers).unwrap();
    assert_eq!(forms, ["[1 [app/id {:k [app/x 2]}]]"]);
    assert_eq!(
        readers.calls,
        [("app/x".to_string(), 15, 23), ("app/id".to_string(), 3, 24)]
    );
}

#[test]
fn quote_and_syntax_quote_apply_to_the_reader_result() {
    let mut readers = Pairs::default();
    let forms = read_with("'#app/id a `(f #app/id b)", &mut readers).unwrap();
    assert_eq!(forms[0], "(quote [app/id a])");
    assert!(forms[1].contains("(quote app/id)") && forms[1].contains("(quote user/b)"));
    assert!(forms[1].contains("(quote user/f)"));
}

#[test]
fn a_tag_without_a_data_reader_stays_e0034() {
    let mut readers = Pairs::default();
    assert_eq!(read_with("#other/id 1", &mut readers), Err("E0034".into()));
    assert_eq!(read_with("#plain 1", &mut readers), Err("E0034".into()));
    assert!(read_source(0, "#app/id 1", &Resolver::new("user")).is_err());
}

#[test]
fn a_failing_data_reader_reports_its_own_diagnostic() {
    let mut readers = Pairs::default();
    assert_eq!(
        read_with("[#app/fail 1]", &mut readers),
        Err("E0047".into())
    );
}

#[test]
fn unselected_branches_and_built_in_tags_do_not_call_data_readers() {
    let mut readers = Pairs::default();
    let forms = read_with(
        "#?(:cljs #app/id 1 :default 2) #uuid \"00000000-0000-0000-0000-000000000000\"",
        &mut readers,
    );
    assert_eq!(forms.unwrap()[0], "2");
    assert!(readers.calls.is_empty());
}

/// Data readers that read every tag, wrapping each as `[tag value]`.
struct Every;

impl DataReaders for Every {
    fn read_tag(
        &mut self,
        tag: &Name,
        value: SForm,
        span: Span,
    ) -> Option<Result<SForm, Diagnostic>> {
        let symbol = Spanned::new(Form::Symbol(tag.clone()), span);
        Some(Ok(Spanned::new(Form::Vector(vec![symbol, value]), span)))
    }

    fn reads_every_tag(&self) -> bool {
        true
    }
}

#[test]
fn readers_of_every_tag_receive_inst_uuid_and_record_tags() {
    let forms = read_source_with(
        0,
        "#inst \"2020\" #uuid \"x\" #a.B {:k 1} #c 1",
        &Resolver::new("user"),
        &mut Every,
    )
    .expect("every tag reads");
    let printed: Vec<String> = forms.iter().map(|form| form.node.to_string()).collect();
    assert_eq!(
        printed,
        ["[inst \"2020\"]", "[uuid \"x\"]", "[a.B {:k 1}]", "[c 1]"]
    );
}
