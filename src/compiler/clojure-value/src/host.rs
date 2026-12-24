//! Host objects of the compiled core in the bootstrap interpreter (#1199).
//!
//! The compiled core builds some JVM types as host objects:
//! `(__cljn-host-object 'clojure.lang.Reduced [x])` is the value `reduced`
//! returns. A [`HostObject`] is that value in the interpreter: a class name
//! and the slots it was built with, so the compiled definitions of
//! `reduced`, `reduced?` and `unreduced` run there unchanged. A host object
//! equals only itself and prints as `#object[class]`.

use crate::Value;

/// A value of a host class, as the compiled core's `__cljn-host-object`
/// builds it.
pub struct HostObject {
    /// The fully qualified class name, such as `clojure.lang.Reduced`.
    pub class: String,
    /// The values the object was built with, read by index.
    pub slots: Vec<Value>,
}
