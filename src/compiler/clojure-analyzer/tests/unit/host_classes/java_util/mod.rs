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

/// `java.util.UUID` registers only the nullary `randomUUID` static (#747), so
/// other members such as `fromString` stay build-time errors.
#[test]
fn uuid_registers_only_the_random_uuid_static() {
    let uuid = CLASSES
        .iter()
        .find(|entry| entry.name == "java.util.UUID")
        .unwrap();
    assert_eq!(uuid.statics, &[("randomUUID", 0)]);
    assert!(uuid.constructors.is_empty());
    assert!(uuid.methods.is_empty());
    assert_eq!(uuid.short_name(), "UUID");
}
