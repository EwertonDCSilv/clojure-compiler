//! Unit tests for host_classes.rs.

use super::*;

/// The registered class `name` with JDK emulation enabled, as default builds
/// resolve classes (#893).
fn find_class(name: &str) -> Option<&'static HostClass> {
    crate::host_classes::find_class(name, JdkEmulation::Enabled)
}

/// [`super::has_instance_method`] with JDK emulation enabled (#893).
fn has_instance_method(method: &str, arity: usize) -> bool {
    super::has_instance_method(method, arity, JdkEmulation::Enabled)
}

/// The compiled core, whose host functions must cover the registry.
const CORE: &str = include_str!("../../../../clojure-native-cli/src/core_compiled.clj");

#[test]
fn string_resolves_by_short_and_qualified_name_only() {
    assert_eq!(
        find_class("String").map(|c| c.name),
        Some("java.lang.String")
    );
    assert_eq!(
        find_class("java.lang.String").map(|c| c.short_name()),
        Some("String")
    );
    assert!(find_class("StringBuffer").is_none());
    assert!(find_class("java.util.String").is_none());
}

#[test]
fn string_builder_is_registered_with_both_constructors() {
    let class = find_class("StringBuilder").expect("StringBuilder registered");
    assert_eq!(class.name, "java.lang.StringBuilder");
    assert_eq!(class.constructors, &[0, 1]);
    assert!(find_class("java.lang.StringBuilder").is_some());
}

#[test]
fn instance_methods_are_matched_by_name_and_arity() {
    assert!(has_instance_method("length", 0));
    assert!(has_instance_method("substring", 2));
    assert!(!has_instance_method("length", 1));
    assert!(has_instance_method("append", 1));
    assert!(has_instance_method("toString", 0));
    assert!(!has_instance_method("append", 2));
    assert!(!has_instance_method("reverse", 0));
    assert_eq!(member_function("charAt", 1), "__cljn-host-charAt-1");
}

#[test]
fn every_registered_member_has_a_compiled_core_function() {
    for class in registry() {
        for (method, arity) in class.methods {
            let definition = format!("(defn {}\n", member_function(method, *arity));
            assert!(CORE.contains(&definition), "missing {definition}");
        }
        for (member, arity) in class.statics {
            let definition = format!("(defn {}\n", static_function(class, member, *arity));
            assert!(CORE.contains(&definition), "missing {definition}");
        }
        for field in class.fields {
            let definition = format!("(defn {}\n", static_field_function(class, field));
            assert!(CORE.contains(&definition), "missing {definition}");
        }
        for arity in class.constructors {
            let (function, _) = constructor_function(class, *arity);
            let definition = format!("(defn {function}\n");
            assert!(CORE.contains(&definition), "missing {definition}");
        }
    }
}

#[test]
fn throwable_hierarchy_resolves_short_names_in_java_lang_only() {
    for (short, name) in [
        ("Throwable", "java.lang.Throwable"),
        ("Exception", "java.lang.Exception"),
        ("RuntimeException", "java.lang.RuntimeException"),
        (
            "IllegalArgumentException",
            "java.lang.IllegalArgumentException",
        ),
        ("IllegalStateException", "java.lang.IllegalStateException"),
        ("ArithmeticException", "java.lang.ArithmeticException"),
        ("StackTraceElement", "java.lang.StackTraceElement"),
    ] {
        assert_eq!(find_class(short).map(|c| c.name), Some(name));
    }
    assert!(
        find_class("ExceptionInfo").is_none(),
        "clojure.lang needs :import"
    );
    assert!(find_class("clojure.lang.ExceptionInfo").is_some());
    assert!(find_class("IOException").is_none());
}

#[test]
fn subclasses_follow_the_registered_superclass_chain() {
    let of = |name: &str| subclasses_of(find_class(name).expect("registered"));
    assert_eq!(
        of("RuntimeException"),
        vec![
            "java.lang.RuntimeException",
            "java.lang.IllegalArgumentException",
            "clojure.lang.ArityException",
            "java.lang.IllegalStateException",
            "java.lang.UnsupportedOperationException",
            "java.lang.ClassCastException",
            "java.lang.IndexOutOfBoundsException",
            "java.lang.StringIndexOutOfBoundsException",
            "java.lang.ArrayIndexOutOfBoundsException",
            "java.lang.ArrayStoreException",
            "java.lang.NegativeArraySizeException",
            "java.lang.NullPointerException",
            "java.lang.ArithmeticException",
            "clojure.lang.ExceptionInfo",
            "java.lang.NumberFormatException",
            "java.util.regex.PatternSyntaxException",
            "java.nio.charset.UnsupportedCharsetException",
            "java.util.NoSuchElementException",
        ]
    );
    assert_eq!(
        of("IllegalStateException"),
        vec!["java.lang.IllegalStateException"]
    );
    assert!(of("Throwable").contains(&"java.lang.Exception"));
    assert!(!of("Exception").contains(&"java.lang.Throwable"));
    assert_eq!(of("String"), vec!["java.lang.String"]);
}

#[test]
fn throwable_constructors_share_a_family_and_members_are_inherited() {
    let exception = find_class("Exception").expect("registered");
    assert_eq!(exception.constructor_family, Some("throwable"));
    assert_eq!(exception.constructors, &[0, 1, 2]);
    assert_eq!(
        find_class("ArithmeticException").map(|c| c.constructors),
        Some(&[0, 1][..])
    );
    assert!(has_instance_method("getMessage", 0));
    assert!(has_instance_method("getStackTrace", 0));
    assert!(has_instance_method("setStackTrace", 1));
    assert!(has_instance_method("getData", 0));
    assert!(has_instance_method("getLineNumber", 0));
    assert!(!has_instance_method("getSuppressed", 0));
}

#[test]
fn every_throwable_class_is_known_to_the_compiled_core() {
    let start = CORE
        .find("(defn- throwable-class?")
        .expect("throwable-class? in core");
    let set = &CORE[start..start + CORE[start..].find("c))").expect("end of the set")];
    let throwable = find_class("Throwable").expect("registered");
    for name in subclasses_of(throwable) {
        assert!(set.contains(name), "{name} missing from throwable-class?");
    }
}

#[test]
fn class_object_and_thread_members_are_registered() {
    assert_eq!(
        find_class("Thread").map(|c| c.statics),
        Some(&[("currentThread", 0), ("sleep", 1), ("sleep", 2)][..])
    );
    assert!(has_instance_method("getName", 0));
    assert!(has_instance_method("getSimpleName", 0));
    assert!(has_instance_method("getClass", 0));
    assert_eq!(find_class("Class").map(|c| c.name), Some("java.lang.Class"));
    assert!(has_instance_method("getContextClassLoader", 0), "#367");
    assert!(!has_instance_method("getContextClassLoader", 1));
}

#[test]
fn compiler_is_a_default_import_with_its_char_map_and_specials_fields() {
    let compiler = find_class("Compiler").expect("Compiler is imported by default");
    assert_eq!(compiler.name, "clojure.lang.Compiler");
    assert_eq!(compiler.fields, &["CHAR_MAP", "specials"], "#1269");
    assert!(find_class("clojure.lang.Compiler").is_some());
    assert!(
        find_class("Named").is_none(),
        "other clojure.lang names need :import"
    );
    assert!(has_instance_method("lastIndexOf", 2));
    assert!(has_instance_method("regionMatches", 4));
    assert!(!has_instance_method("regionMatches", 5));
}

#[test]
fn persistent_queue_needs_import_and_has_its_empty_field() {
    let queue = find_class("clojure.lang.PersistentQueue").expect("queue is registered");
    assert_eq!(queue.fields, &["EMPTY"]);
    assert!(
        find_class("PersistentQueue").is_none(),
        "clojure.lang names need :import"
    );
}

#[test]
fn slf4j_classes_need_import_and_cover_the_pedestal_log_members() {
    assert!(
        find_class("LoggerFactory").is_none(),
        "org.slf4j needs :import"
    );
    let factory = find_class("org.slf4j.LoggerFactory").expect("factory is registered");
    assert_eq!(factory.statics, &[("getLogger", 1)]);
    let mdc = find_class("org.slf4j.MDC").expect("MDC is registered");
    assert_eq!(mdc.statics, &[("getMDCAdapter", 0)]);
    assert!(find_class("org.slf4j.Logger").is_some());
    assert!(find_class("org.slf4j.spi.MDCAdapter").is_some());
    for level in ["trace", "debug", "info", "warn", "error"] {
        assert!(has_instance_method(level, 1) && has_instance_method(level, 2));
        assert!(!has_instance_method(level, 3), "no slf4j format varargs");
    }
    assert!(has_instance_method("isDebugEnabled", 0));
    assert!(has_instance_method("setContextMap", 1));
}

#[test]
fn pattern_registers_the_adr_0022_members_and_its_exception() {
    let pattern = find_class("java.util.regex.Pattern").expect("registered");
    assert_eq!(pattern.statics, &[("compile", 1), ("quote", 1)]);
    assert_eq!(pattern.methods, &[("pattern", 0), ("matcher", 1)]);
    assert!(
        pattern.constructors.is_empty(),
        "Pattern has no constructor"
    );
    let matcher = find_class("java.util.regex.Matcher").expect("registered");
    assert_eq!(
        matcher.methods,
        &[("matches", 0), ("group", 0), ("group", 1)]
    );
    let error = find_class("java.util.regex.PatternSyntaxException").expect("registered");
    assert_eq!(error.superclass, Some("java.lang.IllegalArgumentException"));
}

#[test]
fn writer_registers_write_append_flush_close_and_needs_an_import() {
    let writer = find_class("java.io.Writer").expect("registered");
    assert_eq!(
        writer.methods,
        &[
            ("write", 1),
            ("write", 3),
            ("append", 1),
            ("append", 3),
            ("flush", 0),
            ("close", 0)
        ]
    );
    assert!(writer.constructors.is_empty() && writer.statics.is_empty());
    assert!(
        find_class("Writer").is_none(),
        "java.io is not imported by default"
    );
    assert!(has_instance_method("write", 1));
}

#[test]
fn java_io_views_extend_their_stream_roots() {
    let pushback = find_class("java.io.PushbackInputStream").expect("registered");
    assert_eq!(pushback.superclass, Some("java.io.InputStream"));
    assert_eq!(
        subclasses_of(find_class("java.io.InputStream").expect("registered")),
        [
            "java.io.InputStream",
            "java.io.ByteArrayInputStream",
            "java.io.PushbackInputStream",
            "java.io.PipedInputStream"
        ]
    );
    let eof = find_class("java.io.EOFException").expect("registered");
    assert_eq!(eof.superclass, Some("java.io.IOException"));
    assert!(
        find_class("InputStream").is_none(),
        "java.io needs an import"
    );
    assert!(has_instance_method("toByteArray", 0) && has_instance_method("unread", 1));
}

#[test]
fn java_nio_buffers_and_channels_are_registered() {
    let buffer = find_class("java.nio.ByteBuffer").expect("registered");
    assert_eq!(buffer.statics, &[("wrap", 1), ("allocate", 1)]);
    assert_eq!(
        subclasses_of(buffer),
        ["java.nio.ByteBuffer", "java.nio.HeapByteBuffer"]
    );
    let readable = find_class("java.nio.channels.ReadableByteChannel").expect("registered");
    assert_eq!(
        subclasses_of(readable),
        [
            "java.nio.channels.ReadableByteChannel",
            "java.nio.channels.Channels$ReadableByteChannelImpl"
        ]
    );
    assert!(has_instance_method("hasRemaining", 0) && has_instance_method("capacity", 0));
}

#[test]
fn ring_string_members_and_long_value_of_are_registered() {
    assert!(has_instance_method("replace", 2));
    assert!(has_instance_method("replaceAll", 2));
    assert!(has_instance_method("toLowerCase", 0));
    assert!(has_instance_method("toUpperCase", 0));
    assert!(has_instance_method("equalsIgnoreCase", 1));
    assert!(!has_instance_method("replace", 1));
    assert!(!has_instance_method("toLowerCase", 1));
    let long = find_class("Long").expect("Long registered");
    assert!(long.statics.contains(&("valueOf", 1)));
    assert!(long.statics.contains(&("parseLong", 1)));
}

#[test]
fn piped_streams_get_bytes_and_execution_exception_are_registered() {
    assert!(has_instance_method("getBytes", 0));
    assert!(has_instance_method("getBytes", 1));
    assert!(has_instance_method("connect", 1));
    assert!(!has_instance_method("getBytes", 2));
    let input = find_class("java.io.PipedInputStream").expect("PipedInputStream");
    assert_eq!(input.constructors, &[0]);
    assert_eq!(input.superclass, Some("java.io.InputStream"));
    let output = find_class("java.io.PipedOutputStream").expect("PipedOutputStream");
    assert_eq!(output.superclass, Some("java.io.OutputStream"));
    let execution = find_class("java.util.concurrent.ExecutionException").expect("registered");
    assert_eq!(execution.superclass, Some("java.lang.Exception"));
    assert!(find_class("ExecutionException").is_none());
}

#[test]
fn java_io_file_has_the_ring_members_and_separator_fields() {
    let file = find_class("java.io.File").expect("File registered");
    assert_eq!(file.constructors, &[1, 2]);
    assert_eq!(file.fields, &["separator", "separatorChar"]);
    for (member, arity) in [
        ("getCanonicalPath", 0),
        ("listFiles", 0),
        ("lastModified", 0),
        ("delete", 0),
        ("length", 0),
    ] {
        assert!(file.methods.contains(&(member, arity)), "{member}");
    }
    assert!(!has_instance_method("listFiles", 1));
    assert!(find_class("File").is_none(), "java.io needs an import");
}

#[test]
fn ring_codec_byte_and_charset_members_are_registered() {
    let string = find_class("String").expect("String registered");
    assert_eq!(string.constructors, &[1, 2, 3]);
    assert!(string.methods.contains(&("getChars", 4)));
    assert!(has_instance_method("contains", 1));
    assert!(!has_instance_method("contains", 2));
    let integer = find_class("Integer").expect("Integer registered");
    for (member, arity) in [("parseInt", 1), ("valueOf", 1), ("valueOf", 2)] {
        assert!(integer.statics.contains(&(member, arity)), "{member}");
    }
    assert!(has_instance_method("byteValue", 0));
    let charset = find_class("java.nio.charset.Charset").expect("Charset registered");
    assert_eq!(charset.statics, &[("forName", 1)]);
    assert!(
        find_class("Charset").is_none(),
        "java.nio.charset needs an import"
    );
    let utf_8 = find_class("sun.nio.cs.UTF_8").expect("UTF_8 registered");
    assert_eq!(utf_8.superclass, Some("java.nio.charset.Charset"));
    for (name, superclass) in [
        (
            "java.nio.charset.UnsupportedCharsetException",
            "java.lang.IllegalArgumentException",
        ),
        (
            "java.io.UnsupportedEncodingException",
            "java.io.IOException",
        ),
        (
            "java.lang.ArrayIndexOutOfBoundsException",
            "java.lang.IndexOutOfBoundsException",
        ),
    ] {
        let class = find_class(name).expect(name);
        assert_eq!(class.superclass, Some(superclass), "{name}");
    }
    assert!(find_class("ArrayIndexOutOfBoundsException").is_some());
}

#[test]
fn ring_codec_base64_tokenizer_and_map_entry_are_registered() {
    let base64 = find_class("java.util.Base64").expect("Base64 registered");
    assert_eq!(base64.statics, &[("getEncoder", 0), ("getDecoder", 0)]);
    assert!(find_class("java.util.Base64$Encoder").is_some());
    assert!(find_class("java.util.Base64$Decoder").is_some());
    assert!(has_instance_method("encode", 1));
    assert!(has_instance_method("decode", 1));
    let tokenizer = find_class("java.util.StringTokenizer").expect("StringTokenizer");
    assert_eq!(tokenizer.constructors, &[1, 2]);
    assert!(has_instance_method("hasMoreTokens", 0));
    assert!(has_instance_method("nextToken", 0));
    assert!(!has_instance_method("nextToken", 1));
    let missing = find_class("java.util.NoSuchElementException").expect("registered");
    assert_eq!(missing.superclass, Some("java.lang.RuntimeException"));
    let entry = find_class("clojure.lang.MapEntry").expect("MapEntry registered");
    assert_eq!(entry.constructors, &[2]);
    assert!(
        find_class("MapEntry").is_none(),
        "clojure.lang needs an import"
    );
}

#[test]
fn character_registry_exposes_only_reader_statics() {
    let class = find_class("Character").expect("Character registered");
    assert_eq!(class.name, "java.lang.Character");
    assert_eq!(
        class.statics,
        &[
            ("digit", 2),
            ("isDigit", 1),
            ("isWhitespace", 1),
            ("valueOf", 1)
        ]
    );
    assert!(class.constructors.is_empty());
    assert!(class.methods.is_empty());
}

#[test]
fn core_classes_resolve_whatever_the_jdk_emulation() {
    for emulation in [JdkEmulation::Enabled, JdkEmulation::Disabled] {
        let string = super::find_class("String", emulation).map(|c| c.name);
        assert_eq!(string, Some("java.lang.String"), "{emulation:?}");
        assert!(super::has_instance_method("length", 0, emulation));
    }
}

#[test]
fn emulated_date_classes_resolve_only_with_emulation_enabled() {
    for name in ["java.util.Date", "java.util.Calendar", "java.sql.Timestamp"] {
        assert!(
            super::find_class(name, JdkEmulation::Enabled).is_some(),
            "{name}"
        );
        assert!(
            super::find_class(name, JdkEmulation::Disabled).is_none(),
            "{name}"
        );
    }
    assert!(super::has_instance_method(
        "getTime",
        0,
        JdkEmulation::Enabled
    ));
    assert!(!super::has_instance_method(
        "getTime",
        0,
        JdkEmulation::Disabled
    ));
    let date = find_class("java.util.Date").expect("registered");
    assert_eq!(
        subclasses_of(date),
        vec!["java.util.Date", "java.sql.Timestamp", "java.sql.Date"]
    );
}

/// `java.util.UUID` is emulated (#896): its `randomUUID` (#747) and
/// `fromString` statics and its `(msb, lsb)` constructor (#1002) resolve only
/// with the emulation enabled.
#[test]
fn emulated_uuid_registers_its_two_statics_behind_the_emulation() {
    let uuid = super::find_class("java.util.UUID", JdkEmulation::Enabled).expect("registered");
    assert_eq!(uuid.statics, &[("randomUUID", 0), ("fromString", 1)]);
    assert_eq!(uuid.constructors, &[2]);
    assert!(uuid.methods.is_empty());
    assert_eq!(uuid.short_name(), "UUID");
    assert!(super::find_class("java.util.UUID", JdkEmulation::Disabled).is_none());
}

/// `java.lang.Double` registers its range constants and non-finite tests
/// (#992) always, beside `parseDouble` and the non-finite constants.
#[test]
fn double_registers_range_constants_and_non_finite_tests() {
    for emulation in [JdkEmulation::Enabled, JdkEmulation::Disabled] {
        let double = super::find_class("java.lang.Double", emulation).expect("registered");
        assert_eq!(
            double.statics,
            &[
                ("parseDouble", 1),
                ("valueOf", 1),
                ("isNaN", 1),
                ("isInfinite", 1)
            ]
        );
        assert_eq!(double.methods, &[("isInfinite", 0), ("isNaN", 0)]);
        assert!(double.fields.contains(&"MAX_VALUE") && double.fields.contains(&"MIN_VALUE"));
    }
}

/// `java.util.Enumeration` and the one-argument `StringTokenizer` constructor
/// are emulated (#976); the two-argument constructor always resolves.
#[test]
fn enumeration_and_the_default_tokenizer_follow_the_emulation() {
    let tokenizer = super::find_class("java.util.StringTokenizer", JdkEmulation::Disabled)
        .expect("always registered");
    assert_eq!(tokenizer.superclass, Some("java.util.Enumeration"));
    assert!(super::admits_constructor(
        tokenizer,
        1,
        JdkEmulation::Enabled
    ));
    assert!(!super::admits_constructor(
        tokenizer,
        1,
        JdkEmulation::Disabled
    ));
    assert!(super::admits_constructor(
        tokenizer,
        2,
        JdkEmulation::Disabled
    ));
    let enumeration =
        super::find_class("java.util.Enumeration", JdkEmulation::Enabled).expect("registered");
    assert_eq!(
        enumeration.methods,
        &[("hasMoreElements", 0), ("nextElement", 0)]
    );
    assert!(super::find_class("java.util.Enumeration", JdkEmulation::Disabled).is_none());
    assert!(!super::has_instance_method(
        "nextElement",
        0,
        JdkEmulation::Disabled
    ));
}

/// `java.io.StringReader` is emulated (#991): a one-argument constructor and
/// `read` and `ready`, under `java.io.Reader`, only with the emulation enabled.
#[test]
fn emulated_string_reader_resolves_only_with_the_emulation() {
    let reader =
        super::find_class("java.io.StringReader", JdkEmulation::Enabled).expect("registered");
    assert_eq!(reader.constructors, &[1]);
    assert_eq!(reader.methods, &[("read", 0), ("ready", 0)]);
    assert_eq!(reader.superclass, Some("java.io.Reader"));
    assert!(super::find_class("java.io.StringReader", JdkEmulation::Disabled).is_none());
}

/// The emulated date classes construct instants as tools.reader does (#897):
/// `GregorianCalendar` takes the field constructors, `Calendar` the field
/// constants and members, `TimeZone` `getTimeZone` and `Timestamp` its nanos.
#[test]
fn emulated_date_classes_register_the_instant_constructors() {
    let enabled = |name| super::find_class(name, JdkEmulation::Enabled).expect("registered");
    assert_eq!(
        enabled("java.util.GregorianCalendar").constructors,
        &[3, 5, 6]
    );
    assert_eq!(enabled("java.sql.Timestamp").constructors, &[1]);
    assert_eq!(enabled("java.util.TimeZone").statics, &[("getTimeZone", 1)]);
    assert!(enabled("java.util.Calendar")
        .fields
        .contains(&"MILLISECOND"));
    for (name, methods) in [
        (
            "java.util.Calendar",
            &[("set", 2), ("setTimeZone", 1), ("getTimeInMillis", 0)][..],
        ),
        ("java.sql.Timestamp", &[("setNanos", 1), ("getNanos", 0)]),
        ("java.util.TimeZone", &[("getID", 0), ("getRawOffset", 0)]),
    ] {
        let class = enabled(name);
        for member in methods {
            assert!(class.methods.contains(member), "{name} {member:?}");
        }
        assert!(super::find_class(name, JdkEmulation::Disabled).is_none());
    }
}

/// `java.text.SimpleDateFormat` is emulated for tools.reader's patterns (#898).
#[test]
fn emulated_simple_date_format_registers_its_pattern_members() {
    let class =
        super::find_class("java.text.SimpleDateFormat", JdkEmulation::Enabled).expect("registered");
    assert_eq!(class.constructors, &[1]);
    assert_eq!(class.methods, &[("setTimeZone", 1), ("format", 1)]);
    assert!(super::find_class("java.text.SimpleDateFormat", JdkEmulation::Disabled).is_none());
}

/// The emulated ThreadLocal resolves by short name and owns its remove member
/// (#899). Iterator.remove is independent of JDK emulation (#1330).
#[test]
fn emulated_thread_local_registers_its_cell_members() {
    let class = super::find_class("ThreadLocal", JdkEmulation::Enabled).expect("registered");
    assert_eq!(class.name, "java.lang.ThreadLocal");
    assert_eq!(class.constructors, &[0]);
    assert_eq!(class.statics, &[("withInitial", 1)]);
    assert!(class.methods.contains(&("remove", 0)));
    assert!(super::find_class("ThreadLocal", JdkEmulation::Disabled).is_none());
    let iterator =
        super::find_class("java.util.Iterator", JdkEmulation::Disabled).expect("native iterator");
    assert!(iterator.methods.contains(&("remove", 0)));
}

/// The runtime's class parent table, which protocol dispatch walks (#1056).
const CLASS_HIERARCHY_C: &str =
    include_str!("../../../../clojure-codegen/runtime/105_class_hierarchy.c");

#[test]
fn the_runtime_hierarchy_lists_every_registered_throwable_superclass() {
    let throwables = registry().filter(|class| inherits_from(class, "java.lang.Throwable"));
    for class in throwables {
        let Some(superclass) = class.superclass else {
            continue;
        };
        let row = format!("{{\"{}\",\n     \"{superclass}", class.name);
        assert!(
            CLASS_HIERARCHY_C.contains(&row),
            "105_class_hierarchy.c lacks {row}"
        );
    }
}

#[test]
fn throwable_class_names_resolve_by_full_or_short_name() {
    assert_eq!(
        throwable_class_name("Exception"),
        Some("java.lang.Exception")
    );
    assert_eq!(
        throwable_class_name("clojure.lang.ExceptionInfo"),
        Some("clojure.lang.ExceptionInfo")
    );
    assert_eq!(
        throwable_class_name("java.io.IOException"),
        Some("java.io.IOException")
    );
    assert_eq!(throwable_class_name("String"), None);
    assert_eq!(throwable_class_name("Missing"), None);
}

/// The #1130 members: `Float/parseFloat`, the radix `parseInt` and
/// `parseLong`, `java.util.Arrays/copyOf` and `Class.isArray`, beside the
/// one-argument parsers they extend.
#[test]
fn parsing_array_copy_and_is_array_members_are_registered() {
    let statics = |class: &str| find_class(class).map(|c| c.statics).unwrap_or(&[]);
    assert!(statics("Float").contains(&("parseFloat", 1)));
    assert!(!statics("Float").contains(&("parseFloat", 2)));
    for (class, member) in [("Integer", "parseInt"), ("Long", "parseLong")] {
        assert!(statics(class).contains(&(member, 1)), "{class}/{member}");
        assert!(statics(class).contains(&(member, 2)), "{class}/{member}");
    }
    assert!(statics("java.util.Arrays").contains(&("copyOf", 2)));
    assert!(find_class("Arrays").is_none(), "java.util is not implicit");
    assert!(has_instance_method("isArray", 0));
    assert!(!has_instance_method("isArray", 1));
    assert_eq!(
        throwable_class_name("NegativeArraySizeException"),
        Some("java.lang.NegativeArraySizeException")
    );
}

/// `String/valueOf`, `java.util.Arrays/copyOfRange` and `.isInfinite` are
/// registered (#1259).
#[test]
fn value_of_copy_of_range_and_is_infinite_are_registered() {
    let string = super::find_class("java.lang.String", JdkEmulation::Enabled).expect("registered");
    assert!(string.statics.contains(&("valueOf", 1)));
    let arrays = super::find_class("java.util.Arrays", JdkEmulation::Enabled).expect("registered");
    assert!(arrays.statics.contains(&("copyOfRange", 3)));
    assert!(has_instance_method("isInfinite", 0));
}

/// The schema.core members (#1345): the function method cache and its
/// `set!`, the two rethrown Throwables, `IdentityHashMap` and `ArrayList`.
#[test]
fn schema_core_host_members_are_registered() {
    assert!(has_instance_method("__methodImplCache", 0));
    assert!(has_instance_method("__methodImplCache", 1));
    for (name, full) in [
        ("InterruptedException", "java.lang.InterruptedException"),
        ("LinkageError", "java.lang.LinkageError"),
    ] {
        assert_eq!(throwable_class_name(name), Some(full));
    }
    let class = |name| super::find_class(name, JdkEmulation::Enabled).expect("registered");
    let list = class("java.util.ArrayList");
    assert!(list.constructors.contains(&0));
    assert!(list.methods.contains(&("add", 1)) && list.methods.contains(&("iterator", 0)));
    let identity = class("java.util.IdentityHashMap");
    assert!(identity.constructors.contains(&0));
    assert!(super::find_class("java.util.IdentityHashMap", JdkEmulation::Disabled).is_none());
}

/// clojure.data.json's java.sql.Date conversion (#1348): a `java.util.Date`
/// subclass, `LocalDate`, `ZoneId/systemDefault` and `ZonedDateTime`.
#[test]
fn sql_date_conversion_members_are_registered() {
    let class = |name| super::find_class(name, JdkEmulation::Enabled).expect("registered");
    let sql_date = class("java.sql.Date");
    assert_eq!(sql_date.superclass, Some("java.util.Date"));
    assert!(sql_date.constructors.contains(&1));
    assert!(sql_date.methods.contains(&("toLocalDate", 0)));
    assert!(class("java.time.LocalDate")
        .methods
        .contains(&("atStartOfDay", 1)));
    assert!(class("java.time.ZoneId")
        .statics
        .contains(&("systemDefault", 0)));
    assert!(class("java.time.ZonedDateTime")
        .methods
        .contains(&("toInstant", 0)));
    assert!(super::find_class("java.sql.Date", JdkEmulation::Disabled).is_none());
}
