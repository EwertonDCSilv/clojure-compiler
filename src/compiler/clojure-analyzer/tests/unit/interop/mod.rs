//! Unit tests for interop.rs.

use super::*;
use crate::host_classes::JdkEmulation;

/// The registered class `name` with JDK emulation enabled, as default builds
/// resolve classes (#893).
fn find_class(name: &str) -> Option<&'static HostClass> {
    crate::host_classes::find_class(name, JdkEmulation::Enabled)
}

fn read(source: &str) -> Vec<SForm> {
    clojure_reader::read_all(0, source).expect("reader")
}

fn lowered(source: &str) -> Result<String, String> {
    let forms = read(source);
    let Form::List(items) = forms[0].node.strip_meta() else {
        panic!("not a call");
    };
    let Form::Symbol(op) = items[0].node.strip_meta() else {
        panic!("no operator");
    };
    let operator = classify(op.ns.as_deref(), &op.name).expect("interop");
    let resolve = Resolvers {
        host: &find_class,
        java: None,
        emulation: JdkEmulation::Enabled,
    };
    lower(operator, &items[1..], forms[0].span, &resolve)
        .map(|form| form.node.to_string())
        .map_err(|d| format!("{} {}", d.code, d.message))
}

#[test]
fn operators_are_classified_by_shape() {
    assert_eq!(
        classify(None, ".length"),
        Some(Operator::Instance("length"))
    );
    assert_eq!(classify(None, "."), Some(Operator::Dot));
    assert_eq!(classify(None, ".."), Some(Operator::DotDot));
    assert_eq!(classify(None, "new"), Some(Operator::New));
    assert_eq!(
        classify(None, "StringBuilder."),
        Some(Operator::Constructor("StringBuilder"))
    );
    assert_eq!(
        classify(Some("Math"), "floorDiv"),
        Some(Operator::Static("Math", "floorDiv"))
    );
    assert_eq!(
        classify(Some("java.util.UUID"), "randomUUID"),
        Some(Operator::Static("java.util.UUID", "randomUUID"))
    );
    assert_eq!(classify(Some("str"), "join"), None);
    assert_eq!(classify(None, "foo."), None);
    assert_eq!(classify(None, "length"), None);
}

#[test]
fn registered_string_members_lower_to_core_functions() {
    assert_eq!(
        lowered("(.length s)"),
        Ok("(clojure.core/__cljn-host-length-0 s)".into())
    );
    assert_eq!(
        lowered("(. s (substring 1 2))"),
        Ok("(clojure.core/__cljn-host-substring-2 s 1 2)".into())
    );
    assert_eq!(
        lowered("(. s charAt 0)"),
        Ok("(clojure.core/__cljn-host-charAt-1 s 0)".into())
    );
    assert_eq!(
        lowered("(.. s (substring 1) length)"),
        Ok("(clojure.core/__cljn-host-length-0 (clojure.core/__cljn-host-substring-1 s 1))".into())
    );
}

#[test]
fn string_builder_constructors_and_methods_lower_to_core_calls() {
    assert_eq!(
        lowered("(StringBuilder.)"),
        Ok("(clojure.core/__cljn-host-new-StringBuilder-0)".into())
    );
    assert_eq!(
        lowered("(new java.lang.StringBuilder 8)"),
        Ok("(clojure.core/__cljn-host-new-StringBuilder-1 8)".into())
    );
    assert_eq!(
        lowered("(.append sb \"x\")"),
        Ok("(clojure.core/__cljn-host-append-1 sb \"x\")".into())
    );
}

#[test]
fn object_constructor_accepts_only_zero_arguments() {
    assert_eq!(
        lowered("(new java.lang.Object)"),
        Ok("(clojure.core/__cljn-host-new-Object-0)".into())
    );
    assert_eq!(
        lowered("(Object. 1)"),
        Err("E0141 membro do host não suportado: Object. com 1 argumento(s)".into())
    );
}

#[test]
fn unregistered_classes_and_members_are_build_errors() {
    assert_eq!(
        lowered("(StringBuffer.)"),
        Err("E0140 classe do host não suportada: StringBuffer".into())
    );
    assert_eq!(
        lowered("(new Foo 1)"),
        Err("E0140 classe do host não suportada: Foo".into())
    );
    assert_eq!(
        lowered("(Character/isLetter c)"),
        Err("E0141 membro do host não suportado: Character/isLetter com 1 argumento(s)".into())
    );
    assert_eq!(
        lowered("(String/valueOf 1)"),
        Err("E0141 membro do host não suportado: String/valueOf com 1 argumento(s)".into())
    );
    assert_eq!(
        lowered("(String. \"a\" \"b\" \"c\")"),
        Err("E0141 membro do host não suportado: String. com 3 argumento(s)".into())
    );
    assert_eq!(
        lowered("(.reverse sb)"),
        Err("E0141 membro do host não suportado: .reverse com 0 argumento(s)".into())
    );
    assert_eq!(
        lowered("(StringBuilder. 1 2)"),
        Err("E0141 membro do host não suportado: StringBuilder. com 2 argumento(s)".into())
    );
    assert_eq!(
        lowered("(.length)"),
        Err("E0141 membro do host não suportado: .length com 0 argumento(s)".into())
    );
    assert_eq!(
        lowered("(. s)"),
        Err("E0141 membro do host não suportado: . com 1 argumento(s)".into())
    );
    assert_eq!(
        lowered("(.. s)"),
        Err("E0141 membro do host não suportado: .. com 1 argumento(s)".into())
    );
}

#[test]
fn throwable_constructors_pass_the_quoted_class_to_their_family() {
    assert_eq!(
        lowered("(IllegalArgumentException. \"bad\")"),
        Ok("(clojure.core/__cljn-host-new-throwable-1 (quote java.lang.IllegalArgumentException) \"bad\")".into())
    );
    assert_eq!(
        lowered("(new Exception)"),
        Ok("(clojure.core/__cljn-host-new-throwable-0 (quote java.lang.Exception))".into())
    );
    assert_eq!(
        lowered("(clojure.lang.ExceptionInfo. m d c)"),
        Ok("(clojure.core/__cljn-host-new-ExceptionInfo-3 m d c)".into())
    );
    assert_eq!(
        lowered("(ArithmeticException. m c)"),
        Err("E0141 membro do host não suportado: ArithmeticException. com 2 argumento(s)".into())
    );
}

#[test]
fn statics_and_imported_classes_lower_to_core_functions() {
    assert_eq!(
        lowered("(Math/floorDiv x 2)"),
        Ok("(clojure.core/__cljn-host-Math-floorDiv-2 x 2)".into())
    );
    assert_eq!(
        lowered("(System/getProperty \"k\" d)"),
        Ok("(clojure.core/__cljn-host-System-getProperty-2 \"k\" d)".into())
    );
    assert_eq!(
        lowered("(java.util.concurrent.atomic.AtomicLong. 5)"),
        Ok("(clojure.core/__cljn-host-new-AtomicLong-1 5)".into())
    );
    assert_eq!(
        lowered("(AtomicLong.)"),
        Err("E0140 classe do host não suportada: AtomicLong".into()),
        "AtomicLong is outside java.lang and needs :import"
    );
    assert_eq!(
        lowered("(Math/floorMod x 2)"),
        Err("E0141 membro do host não suportado: Math/floorMod com 2 argumento(s)".into())
    );
}

#[test]
fn a_class_target_with_that_static_is_a_static_call() {
    assert_eq!(
        lowered("(. Thread currentThread)"),
        Ok("(clojure.core/__cljn-host-Thread-currentThread-0)".into())
    );
    assert_eq!(
        lowered("(.currentThread Thread)"),
        Ok("(clojure.core/__cljn-host-Thread-currentThread-0)".into())
    );
    assert_eq!(
        lowered("(.. Thread currentThread getContextClassLoader (loadClass \"a.B\"))"),
        Ok("(clojure.core/__cljn-host-loadClass-1 \
            (clojure.core/__cljn-host-getContextClassLoader-0 \
            (clojure.core/__cljn-host-Thread-currentThread-0)) \"a.B\")"
            .into())
    );
    assert_eq!(
        lowered("(.getName Thread)"),
        Ok("(clojure.core/__cljn-host-getName-0 Thread)".into()),
        "a member that is not a static of the class stays an instance call"
    );
    assert_eq!(
        lowered("(.currentThread thread)"),
        Err("E0141 membro do host não suportado: .currentThread com 0 argumento(s)".into()),
        "a lowercase target is a value"
    );
}

#[test]
fn bridge_lowers_unregistered_classes_and_guards_registered_members() {
    let forms = read("(java.text.SimpleDateFormat. \"yyyy\") (.format f d) (.toLowerCase s)");
    let java = |name: &str| name.to_string();
    // `--jvm-interop` disables the emulated JDK classes by default (#893), so
    // the emulated SimpleDateFormat (#898) goes to the bridge.
    let host = |name: &str| crate::host_classes::find_class(name, JdkEmulation::Disabled);
    let resolve = Resolvers {
        host: &host,
        java: Some(&java),
        emulation: JdkEmulation::Disabled,
    };
    let lowered: Vec<String> = forms
        .iter()
        .map(|form| {
            let Form::List(items) = form.node.strip_meta() else {
                panic!("not a call");
            };
            let Form::Symbol(op) = items[0].node.strip_meta() else {
                panic!("no operator");
            };
            let operator = classify(op.ns.as_deref(), &op.name).expect("interop");
            lower(operator, &items[1..], form.span, &resolve)
                .expect("lowered")
                .node
                .to_string()
        })
        .collect();
    assert_eq!(
        lowered[0],
        "(clojure.core/__cljn-jvm 0 \"java.text.SimpleDateFormat\" [\"yyyy\"])"
    );
    assert_eq!(lowered[1], "(clojure.core/__cljn-jvm 1 f [\"format\" d])");
    assert!(
        lowered[2].starts_with("(let* [__cljn-jvm-receiver s]"),
        "{}",
        lowered[2]
    );
}

#[test]
fn character_static_reader_method_uses_native_core() {
    assert_eq!(
        lowered("(Character/isDigit c)"),
        Ok("(clojure.core/__cljn-host-Character-isDigit-1 c)".into())
    );
}
