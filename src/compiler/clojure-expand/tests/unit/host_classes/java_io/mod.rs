//! Runtime characterization of the const stream descriptor and registry contract.

use super::*;

/// Runtime construction preserves the registered stream's arity and inheritance.
#[test]
fn pushback_stream_descriptor_matches_the_registered_native_view() {
    let class = stream_class(
        std::hint::black_box("java.io.PushbackInputStream"),
        &[1],
        &[("unread", 1)],
        Some(INPUT_STREAM),
    );
    let registered = CLASSES
        .iter()
        .find(|entry| entry.name == class.name)
        .unwrap();
    assert_eq!(registered.constructors, class.constructors);
    assert_eq!(registered.methods, class.methods);
    assert_eq!(registered.superclass, class.superclass);
    assert!(class.statics.is_empty());
    assert!(class.fields.is_empty());
    assert_eq!(class.constructor_family, None);
}
