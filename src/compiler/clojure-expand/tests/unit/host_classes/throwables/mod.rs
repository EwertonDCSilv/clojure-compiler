//! Unit tests for host_classes/throwables.rs.

use super::*;

/// A class built at run time by [`throwable_class`] takes the Throwable
/// constructors and family, inherits its members, and names its superclass.
#[test]
fn throwable_classes_take_the_family_constructors_and_superclass() {
    let name = std::hint::black_box("java.lang.IllegalStateException");
    let class = throwable_class(name, "java.lang.RuntimeException");
    assert_eq!(class.name, name);
    assert_eq!(class.constructors, &[0, 1, 2]);
    assert!(class.methods.is_empty() && class.statics.is_empty() && class.fields.is_empty());
    assert_eq!(class.superclass, Some("java.lang.RuntimeException"));
    assert_eq!(class.constructor_family, Some("throwable"));
}

/// Every class of the family has a distinct name, and each superclass it
/// names is a class of the family.
#[test]
fn every_superclass_of_the_family_is_registered_here() {
    let names: Vec<&str> = CLASSES.iter().map(|class| class.name).collect();
    for class in &CLASSES {
        assert_eq!(
            names.iter().filter(|name| **name == class.name).count(),
            1,
            "{}",
            class.name
        );
        if let Some(superclass) = class.superclass {
            assert!(
                names.contains(&superclass),
                "{} extends {superclass}",
                class.name
            );
        }
    }
}
