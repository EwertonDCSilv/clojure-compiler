//! The slf4j classes of the native provider (#367): the logger and the MDC
//! adapter, which mirror the pinned reference provider slf4j-simple 2.0.17.
//! The compiled core implements every member (`__cljn-host-*`).

use super::{static_class, HostClass};

/// `org.slf4j.Logger` (#367): the native slf4j provider's logger, which mirrors
/// the pinned reference provider slf4j-simple 2.0.17 (see the compiled core).
const SLF4J_LOGGER: HostClass = HostClass {
    name: "org.slf4j.Logger",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[
        ("getName", 0),
        ("isTraceEnabled", 0),
        ("isDebugEnabled", 0),
        ("isInfoEnabled", 0),
        ("isWarnEnabled", 0),
        ("isErrorEnabled", 0),
        ("trace", 1),
        ("trace", 2),
        ("debug", 1),
        ("debug", 2),
        ("info", 1),
        ("info", 2),
        ("warn", 1),
        ("warn", 2),
        ("error", 1),
        ("error", 2),
    ],
    superclass: None,
    constructor_family: None,
};

/// `org.slf4j.spi.MDCAdapter` (#367): the no-op adapter of slf4j-simple.
const SLF4J_MDC_ADAPTER: HostClass = HostClass {
    name: "org.slf4j.spi.MDCAdapter",
    constructors: &[],
    statics: &[],
    fields: &[],
    methods: &[
        ("get", 1),
        ("put", 2),
        ("remove", 1),
        ("clear", 0),
        ("setContextMap", 1),
        ("getCopyOfContextMap", 0),
    ],
    superclass: None,
    constructor_family: None,
};

/// The slf4j classes of the registry: the logger, the MDC adapter and the
/// static `LoggerFactory` and `MDC` that return them.
pub(super) static CLASSES: [HostClass; 4] = [
    SLF4J_LOGGER,
    SLF4J_MDC_ADAPTER,
    static_class("org.slf4j.LoggerFactory", &[("getLogger", 1)]),
    static_class("org.slf4j.MDC", &[("getMDCAdapter", 0)]),
];
