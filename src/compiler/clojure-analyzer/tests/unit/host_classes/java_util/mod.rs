//! Runtime characterization of the const codec descriptor and registry contract.

use super::*;

/// The encoder view has instance methods but no construction or inherited state.
#[test]
fn base64_encoder_descriptor_matches_the_registered_slotless_view() {
    let class = method_class(
        std::hint::black_box("java.util.Base64$Encoder"),
        &[("encode", 1)],
    );
    let registered = CLASSES
        .iter()
        .find(|entry| entry.name == class.name)
        .unwrap();
    assert_eq!(registered.methods, class.methods);
    assert!(class.constructors.is_empty());
    assert!(class.statics.is_empty());
    assert!(class.fields.is_empty());
    assert_eq!(class.superclass, None);
    assert_eq!(class.constructor_family, None);
}
