//! Unit tests for string_builders.rs: the runtime's `__cljn-sb-*`
//! primitives (#1281).

use super::*;

fn s(text: &str) -> Value {
    Value::Str(text.into())
}

fn builder_of(text: &str) -> Value {
    let sb = new(&[Value::Int(16)]).expect("builder");
    append(&[sb.clone(), s(text)]).expect("append");
    sb
}

fn content(sb: &Value) -> String {
    text(builder(Some(sb)).expect("builder")).into()
}

fn eval(src: &str) -> Result<String, String> {
    let mut it = crate::test_support::with_core().expect("core deve carregar");
    it.eval_source("test", src)
        .map(|value| clojure_value::pr_str(&value))
        .map_err(|error| error.msg)
}

#[test]
fn append_grows_the_text_and_the_jvm_capacity() {
    let sb = new(&[Value::Int(2)]).unwrap();
    append(&[sb.clone(), s("abc")]).unwrap();
    assert_eq!(content(&sb), "abc");
    assert_eq!(capacity(builder(Some(&sb)).unwrap()), 6);
    append(&[sb.clone(), s("😀")]).unwrap();
    assert_eq!(units(builder(Some(&sb)).unwrap()).len(), 5);
    assert_eq!(capacity(builder(Some(&sb)).unwrap()), 6);
    assert_eq!(next_capacity(16, 40), 40);
    assert_eq!(next_capacity(16, 17), 34);
}

#[test]
fn delete_and_resize_edit_utf16_units() {
    let sb = builder_of("héllo");
    delete(&[sb.clone(), Value::Int(1)]).unwrap();
    assert_eq!(content(&sb), "hllo");
    assert_eq!(resize(&[sb.clone(), Value::Int(2)]).unwrap(), Value::Nil);
    assert_eq!(content(&sb), "hl");
    resize(&[sb.clone(), Value::Int(3)]).unwrap();
    assert_eq!(content(&sb), "hl\0");
}

#[test]
fn bad_receivers_indices_and_capacities_fail_with_the_runtime_message() {
    let sb = builder_of("ab");
    let message = delete(&[sb.clone(), Value::Int(2)]).unwrap_err();
    assert!(message.contains("índice fora dos limites"), "{message}");
    assert!(resize(&[sb.clone(), Value::Int(-1)]).is_err());
    assert!(append(&[sb, Value::Int(1)])
        .unwrap_err()
        .contains("esperava string"));
    assert!(new(&[Value::Int(-1)]).unwrap_err().contains("capacidade"));
    assert!(builder(Some(&s("x")))
        .err()
        .is_some_and(|e| e.contains("receptor")));
}

#[test]
fn compiled_core_members_use_the_builder() {
    let source = "(let [sb (StringBuilder. \"ab\")]
                    (.append sb 1) (.append sb nil) (.deleteCharAt sb 0)
                    [(str sb) (.length sb) (.capacity sb) (.toString sb)
                     (pr-str sb) (instance? StringBuilder sb)])";
    assert_eq!(
        eval(source).unwrap(),
        "[\"b1null\" 6 18 \"b1null\" \
         \"#object[java.lang.StringBuilder \\\"b1null\\\"]\" true]"
    );
}

#[test]
fn a_builder_is_a_char_sequence() {
    let source = "(let [sb (StringBuilder. \"ab\")]
                    [(count sb) (seq sb) (first sb) (empty? sb) (empty? (StringBuilder.))
                     (nth sb 1) (nth sb 5 :none)])";
    assert_eq!(
        eval(source).unwrap(),
        "[2 (\\a \\b) \\a false true \\b :none]"
    );
}

#[test]
fn appends_after_to_string_leave_the_returned_string_unchanged() {
    let sb = builder_of("ab");
    let Some(Value::Str(before)) = builder(Some(&sb)).ok().and_then(|b| b.slot(TEXT)) else {
        panic!("builder text");
    };
    append(&[sb.clone(), s("c")]).expect("append");
    assert_eq!((before.as_str(), content(&sb).as_str()), ("ab", "abc"));
    assert_eq!(text(builder(Some(&sb)).expect("builder")).unit_count(), 3);
}
