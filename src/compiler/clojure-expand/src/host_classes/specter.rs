//! `com.rpl.specter.MutableCell` (#1299): the one Java class that specter
//! ships in its own sources (`src/java/com/rpl/specter/MutableCell.java`),
//! which the compiler cannot compile. Its `:clj` branch imports it as the
//! mutable box of its navigators. The compiled core implements the members
//! (`__cljn-host-*`) as the box AtomicReference uses, in both engines.

use super::HostClass;

/// `com.rpl.specter.MutableCell`: a mutable box with a one-argument
/// constructor, `.get` and a `.set` that returns nil, as specter 1.1.4's
/// class does; needs `:import` or its full name.
const MUTABLE_CELL: HostClass = HostClass {
    name: "com.rpl.specter.MutableCell",
    constructors: &[1],
    statics: &[],
    fields: &[],
    methods: &[("get", 0), ("set", 1)],
    superclass: None,
    constructor_family: None,
};

/// The specter classes of the registry.
pub(super) static CLASSES: [HostClass; 1] = [MUTABLE_CELL];
