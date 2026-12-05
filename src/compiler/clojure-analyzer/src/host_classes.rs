//! The closed registry of basic JDK classes compiled natively (ADR-0021, #323).
//!
//! Each entry lists a class by fully qualified name with the constructors, static
//! members and instance methods that native code provides, by name and argument
//! count (the receiver of an instance method is not counted). The registry is
//! data only: `interop` lowers a registered member to a call of the compiled-core
//! function named by [`member_function`], which dispatches on the runtime type of
//! its receiver. Anything absent is rejected at build time (E0140/E0141). The
//! registry grows only through the delivery slices of epic #248; there is no
//! reflection and no class loading.

/// One supported host class.
#[derive(Debug)]
pub(crate) struct HostClass {
    /// Fully qualified class name, e.g. `java.lang.String`.
    pub(crate) name: &'static str,
    /// Supported constructor argument counts.
    pub(crate) constructors: &'static [usize],
    /// Supported static members as `(name, argument count)`.
    pub(crate) statics: &'static [(&'static str, usize)],
    /// Supported instance methods as `(name, argument count without the receiver)`.
    pub(crate) methods: &'static [(&'static str, usize)],
}

impl HostClass {
    /// The class name without its package, e.g. `String`.
    pub(crate) fn short_name(&self) -> &'static str {
        self.name.rsplit('.').next().unwrap_or(self.name)
    }

    /// Whether the short name resolves without `:import`, as for `java.lang`.
    fn implicitly_imported(&self) -> bool {
        self.name
            .strip_prefix("java.lang.")
            .is_some_and(|rest| !rest.contains('.'))
    }
}

/// `java.lang.String`: UTF-16 indexed members over native strings (ADR-0021 §5).
const STRING: HostClass = HostClass {
    name: "java.lang.String",
    constructors: &[],
    statics: &[],
    methods: &[
        ("length", 0),
        ("charAt", 1),
        ("substring", 1),
        ("substring", 2),
        ("indexOf", 1),
        ("indexOf", 2),
        ("toString", 0),
    ],
};

/// `java.lang.StringBuilder`: a mutable native buffer with UTF-16 lengths and the
/// JVM capacity rule (ADR-0021, #324). `(StringBuilder. x)` takes a capacity or an
/// initial string.
const STRING_BUILDER: HostClass = HostClass {
    name: "java.lang.StringBuilder",
    constructors: &[0, 1],
    statics: &[],
    methods: &[
        ("append", 1),
        ("length", 0),
        ("toString", 0),
        ("capacity", 0),
    ],
};

/// Every registered class.
pub(crate) const REGISTRY: &[HostClass] = &[STRING, STRING_BUILDER];

/// The registered class named `name`, by fully qualified name or, for implicitly
/// imported packages, by short name.
pub(crate) fn find_class(name: &str) -> Option<&'static HostClass> {
    REGISTRY.iter().find(|class| {
        class.name == name || (class.implicitly_imported() && class.short_name() == name)
    })
}

/// Whether some registered class defines instance method `method` with `arity`
/// arguments; dispatch among those classes happens at run time.
pub(crate) fn has_instance_method(method: &str, arity: usize) -> bool {
    REGISTRY
        .iter()
        .any(|class| class.methods.contains(&(method, arity)))
}

/// The compiled-core function implementing a registered member: instance methods
/// are `__cljn-host-<method>-<arity>`, shared by every class that defines them.
pub(crate) fn member_function(method: &str, arity: usize) -> String {
    format!("__cljn-host-{method}-{arity}")
}

#[cfg(test)]
#[path = "../tests/unit/host_classes/mod.rs"]
mod tests;
