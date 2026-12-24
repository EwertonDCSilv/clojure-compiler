//! Unit tests for jvm_hash.rs: each expected value is the `hashCode` the
//! pinned Clojure 1.12.5 JVM printed for the same constant.

use super::*;

fn hash_of(source: &str) -> Option<i32> {
    let form = clojure_reader::read_all(0, source)
        .expect("reader")
        .remove(0);
    hash_code(&form.node)
}

#[test]
fn scalars_hash_as_their_java_objects() {
    assert_eq!(hash_of("nil"), Some(0));
    assert_eq!(hash_of("true"), Some(1231));
    assert_eq!(hash_of("false"), Some(1237));
    assert_eq!(hash_of("\\c"), Some(99));
    assert_eq!(hash_of("\\A"), Some(65));
    assert_eq!(hash_of("1.5"), Some(1_073_217_536));
}

#[test]
fn longs_fold_their_halves() {
    assert_eq!(long_hash_code(-1), 0);
    assert_eq!(long_hash_code(4_294_967_296), 1);
    assert_eq!(hash_of("2147483648"), Some(i32::MIN));
    assert_eq!(hash_of("-5"), Some(4));
}

#[test]
fn strings_hash_their_utf16_units() {
    assert_eq!(hash_of("\"\""), Some(0));
    assert_eq!(hash_of("\"s\""), Some(115));
    assert_eq!(hash_of("\"Aa\""), hash_of("\"BB\""));
    assert_eq!(hash_of("\"é\""), Some(233));
    assert_eq!(string_hash_code("日本"), 835_047);
}

#[test]
fn symbols_and_keywords_hash_as_clojure_lang() {
    assert_eq!(hash_of("x"), Some(-1_640_523_857));
    assert_eq!(hash_of("a/b"), Some(-1_640_525_104));
    assert_eq!(hash_of(":k"), Some(1_013_911_217));
    assert_eq!(hash_of(":a/b"), Some(1_013_910_665));
    assert_eq!(hash_of(":abc"), Some(1_020_002_796));
    assert_eq!(hash_of(":abcd"), Some(1_203_893_444));
}

#[test]
fn vectors_combine_their_items() {
    assert_eq!(hash_of("[]"), Some(1));
    assert_eq!(hash_of("[nil]"), Some(31));
    assert_eq!(hash_of("[1 2]"), Some(994));
}

#[test]
fn exact_numbers_hash_as_the_numbers_they_read_as() {
    assert_eq!(hash_of("1/2"), Some(3));
    assert_eq!(hash_of("[1 1/2]"), Some(995));
    assert_eq!(hash_of("[1.5M 2N]"), Some(15409));
}

#[test]
fn an_unreproduced_constant_has_no_hash() {
    assert_eq!(hash_of("#\"a\""), None);
    assert_eq!(hash_of("1701411834604692317316873037158841057270N"), None);
}
