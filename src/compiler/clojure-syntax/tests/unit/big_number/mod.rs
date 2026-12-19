//! Unit tests for big_number.rs.

use super::*;

fn span() -> Span {
    Span::new(0, 2, 5)
}

#[test]
fn a_bigint_literal_round_trips_through_its_form() {
    let form = big_number_form(BigNumberKind::BigInt, &["-42"], span());
    let number = BigNumber::of(&form.node).unwrap();
    assert_eq!(number.kind, BigNumberKind::BigInt);
    assert_eq!(number.text, "-42");
    assert_eq!(number.denominator, None);
    assert_eq!(form.node.to_string(), "-42N");
    assert_eq!(form.span, span());
}

#[test]
fn other_lists_are_not_big_numbers() {
    let at = |node| Spanned::new(node, span());
    let symbol = |ns: Option<&str>, name: &str| {
        at(Form::Symbol(Name {
            ns: ns.map(str::to_string),
            name: name.to_string(),
        }))
    };
    let text = at(Form::Str("1".to_string()));
    let unqualified = Form::List(vec![symbol(None, "__cljn-bigint-literal"), text.clone()]);
    let other = Form::List(vec![symbol(Some("clojure.core"), "bigint"), text.clone()]);
    let no_text = Form::List(vec![
        symbol(Some("clojure.core"), "__cljn-bigint-literal"),
        at(Form::Int(1)),
    ]);
    let extra = Form::List(vec![
        symbol(Some("clojure.core"), "__cljn-bigint-literal"),
        text.clone(),
        text,
    ]);
    for form in [unqualified, other, no_text, extra, Form::Int(1)] {
        assert_eq!(BigNumber::of(&form), None, "{form}");
    }
}

#[test]
fn a_ratio_literal_keeps_its_numerator_and_denominator() {
    let form = big_number_form(BigNumberKind::Ratio, &["-4", "2"], span());
    let number = BigNumber::of(&form.node).unwrap();
    assert_eq!(number.kind, BigNumberKind::Ratio);
    assert_eq!(number.texts().collect::<Vec<_>>(), ["-4", "2"]);
    assert_eq!(form.node.to_string(), "-4/2");
    let short = big_number_form(BigNumberKind::Ratio, &["1"], span());
    assert_eq!(BigNumber::of(&short.node), None);
}

#[test]
fn a_bigdecimal_literal_prints_with_its_suffix() {
    let form = big_number_form(BigNumberKind::BigDecimal, &["1e3"], span());
    let number = BigNumber::of(&form.node).unwrap();
    assert_eq!(number.kind, BigNumberKind::BigDecimal);
    assert_eq!(form.node.to_string(), "1e3M");
}
