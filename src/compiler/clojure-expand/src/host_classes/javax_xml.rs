//! The `javax.xml` classes whose static constants macros read while they
//! expand (#1270). The compiled core implements every field
//! (`__cljn-host-<Class>-<field>`).

use super::HostClass;

/// `javax.xml.stream.XMLStreamConstants`: the event type codes of a StAX
/// reader, which data.xml's `static-case` evaluates as `case` keys (#1270).
pub(super) const XML_STREAM_CONSTANTS: HostClass = HostClass {
    name: "javax.xml.stream.XMLStreamConstants",
    constructors: &[],
    statics: &[],
    fields: &[
        "START_ELEMENT",
        "END_ELEMENT",
        "PROCESSING_INSTRUCTION",
        "CHARACTERS",
        "COMMENT",
        "SPACE",
        "START_DOCUMENT",
        "END_DOCUMENT",
        "ENTITY_REFERENCE",
        "ATTRIBUTE",
        "DTD",
        "CDATA",
        "NAMESPACE",
        "NOTATION_DECLARATION",
        "ENTITY_DECLARATION",
    ],
    methods: &[],
    superclass: None,
    constructor_family: None,
};
