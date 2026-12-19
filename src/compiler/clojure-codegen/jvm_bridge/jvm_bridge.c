/*
 * Generic JVM bridge (ADR-0024 amendment, #459).
 *
 * `build --jvm-interop` appends this fragment to the runtime translation unit
 * (it is not part of RUNTIME_C), after a prelude that defines:
 * - `cljn_bridge_class` and `cljn_bridge_class_len`: the bytes of
 *   cljn/bridge/Invoke.class;
 * - `cljn_jvm_classpath`: the classpath recorded by --jvm-classpath.
 *
 * Before main, the fragment installs `jvm_hooks` (00_types.c). The JVM is
 * loaded with dlopen and created only by the first bridge operation:
 * - libjvm: $CLJN_JVM_LIB, else $JAVA_HOME/lib/server/libjvm.so;
 * - classpath: $CLJN_JVM_CLASSPATH, else the recorded one.
 *
 * Values: nil, booleans, fixnums, bytes, doubles, characters, strings and byte
 * arrays are copied, and a keyword passes as the string of its text without the
 * colon (ADR-0020 §3, #596), and a class name symbol as its Class (#604). A
 * Class result becomes that symbol. Java's writes to a byte array argument are copied
 * back after the call. A T_JAVA handle passes its reference; any other native
 * value is the catchable
 * error :jvm-unsupported-value, raised before any Java code runs and naming the
 * operand's :index and :native-type (#594). A Java byte[] result becomes a
 * native byte array; a result other than those scalars, including a long
 * outside the fixnum range, becomes a new handle. A Java throwable is rethrown natively as a handle of itself.
 * Failures to find or start the JVM throw :jvm-unavailable.
 *
 * GC: a handle owns one JNI global reference, released by the sweep
 * (jb_release). Arguments are rooted by the generated caller; each operation
 * allocates at most one native value after its Java work is done. Local
 * references live in one JNI local frame per operation, popped before any
 * native throw (longjmp) leaves it. ABI: single-threaded (ADR-0023); only the
 * thread that created the JVM uses `jb.env`.
 */
#include <dlfcn.h>
#include <locale.h>
#include <jni.h>

/* JNI local references one operation may hold at once. */
enum { JB_LOCAL_FRAME = 64 };

/* JNI_CreateJavaVM, resolved from libjvm with dlsym. */
typedef jint (*JbCreateVm)(JavaVM **, void **, void *);

/* Cached JVM state. INVARIANT: `env` is NULL until jb_start succeeds; every
 * class below is then a global reference and every method ID valid. */
static struct {
    JNIEnv *env;
    jclass invoke, object, boolean, character, number, string;
    jclass long_class, integer, short_class, byte_class, double_class, float_class;
    jclass byte_array; /* byte[] */
    jmethodID construct, call, call_static, field, is_instance, print_form, take_ambiguity, class_name;
    jmethodID collection, items, equiv, compare, integer_key, hasheq, class_for, name_of;
    jclass class_class; /* java.lang.Class */
    jclass map_class; /* java.util.Map */
    jobject unsupported, missing; /* Invoke.UNSUPPORTED and Invoke.MISSING */
    jmethodID boolean_of, char_of, long_of, double_of, byte_of;
    jmethodID boolean_value, char_value, long_value, double_value;
} jb;

/*
 * Decode WTF-8 `p[0..len)` into UTF-16 units at `out` and return the unit count.
 * Code points above U+FFFF become surrogate pairs; lone surrogates (WTF-8)
 * pass through; a truncated final sequence becomes U+FFFD. `out` must hold
 * `len` units: no sequence yields more units than bytes. Pure; O(len).
 */
static size_t jb_utf16_from_wtf8(const unsigned char *p, size_t len, uint16_t *out) {
    size_t n = 0;
    size_t i = 0;
    while (i < len) {
        uint32_t c = p[i];
        size_t extra = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : c >= 0xC0 ? 1 : 0;
        if (i + extra >= len && extra > 0) {
            out[n++] = 0xFFFD;
            break;
        }
        c &= extra == 3 ? 0x07u : extra == 2 ? 0x0Fu : extra == 1 ? 0x1Fu : 0x7Fu;
        for (size_t k = 1; k <= extra; k++) {
            c = (c << 6) | (p[i + k] & 0x3Fu);
        }
        i += extra + 1;
        if (c > 0xFFFF) {
            c -= 0x10000;
            out[n++] = (uint16_t)(0xD800 + (c >> 10));
            out[n++] = (uint16_t)(0xDC00 + (c & 0x3FF));
        } else {
            out[n++] = (uint16_t)c;
        }
    }
    return n;
}

/* The code point at units[*i], joining a surrogate pair; advances *i past it. */
static uint32_t jb_code_point(const uint16_t *units, size_t n, size_t *i) {
    uint32_t c = units[*i];
    *i += 1;
    int high = c >= 0xD800 && c < 0xDC00;
    if (high && *i < n && units[*i] >= 0xDC00 && units[*i] < 0xE000) {
        c = 0x10000 + ((c - 0xD800) << 10) + (uint32_t)(units[*i] - 0xDC00);
        *i += 1;
    }
    return c;
}

/*
 * Encode UTF-16 `units[0..n)` as WTF-8 at `out` and return the byte count. A
 * pair becomes one 4-byte sequence; a lone surrogate stays a 3-byte sequence,
 * as the runtime's strings allow (#322). `out` must hold 3 * n bytes. Pure; O(n).
 */
static size_t jb_wtf8_from_utf16(const uint16_t *units, size_t n, char *out) {
    size_t len = 0;
    size_t i = 0;
    while (i < n) {
        uint32_t c = jb_code_point(units, n, &i);
        if (c < 0x80) {
            out[len++] = (char)c;
            continue;
        }
        if (c < 0x800) {
            out[len++] = (char)(0xC0 | (c >> 6));
        } else if (c < 0x10000) {
            out[len++] = (char)(0xE0 | (c >> 12));
            out[len++] = (char)(0x80 | ((c >> 6) & 0x3F));
        } else {
            out[len++] = (char)(0xF0 | (c >> 18));
            out[len++] = (char)(0x80 | ((c >> 12) & 0x3F));
            out[len++] = (char)(0x80 | ((c >> 6) & 0x3F));
        }
        out[len++] = (char)(0x80 | (c & 0x3F));
    }
    return len;
}

/* Throw {:kind kind :message message}. Allocates; never returns. */
static void jb_throw(const char *kind, const char *message) {
    maybe_gc();
    gc_disabled++;
    Value m = cljn_map_alloc(2);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw(kind, (long)strlen(kind)));
    cljn_map_set(m, 1, cljn_kw("message", 7), cljn_str_from(message, (long)strlen(message)));
    gc_disabled--;
    cljn_throw(m);
}

/* A global reference to class `name`, or NULL with a pending exception. */
static jclass jb_class(const char *name) {
    jclass local = (*jb.env)->FindClass(jb.env, name);
    return local ? (jclass)(*jb.env)->NewGlobalRef(jb.env, local) : NULL;
}

/* Cache the classes the conversions test; false when one is missing. */
static int jb_cache_classes(void) {
    jb.object = jb_class("java/lang/Object");
    jb.boolean = jb_class("java/lang/Boolean");
    jb.character = jb_class("java/lang/Character");
    jb.number = jb_class("java/lang/Number");
    jb.string = jb_class("java/lang/String");
    jb.long_class = jb_class("java/lang/Long");
    jb.integer = jb_class("java/lang/Integer");
    jb.short_class = jb_class("java/lang/Short");
    jb.byte_class = jb_class("java/lang/Byte");
    jb.double_class = jb_class("java/lang/Double");
    jb.float_class = jb_class("java/lang/Float");
    jb.map_class = jb_class("java/util/Map");
    jb.byte_array = jb_class("[B");
    jb.class_class = jb_class("java/lang/Class");
    return !(*jb.env)->ExceptionCheck(jb.env);
}

/* Cache the boxing and unboxing methods; false on a pending exception. */
static int jb_cache_boxing(void) {
    JNIEnv *e = jb.env;
    jb.boolean_of = (*e)->GetStaticMethodID(e, jb.boolean, "valueOf", "(Z)Ljava/lang/Boolean;");
    jb.char_of = (*e)->GetStaticMethodID(e, jb.character, "valueOf", "(C)Ljava/lang/Character;");
    jb.long_of = (*e)->GetStaticMethodID(e, jb.long_class, "valueOf", "(J)Ljava/lang/Long;");
    jb.double_of = (*e)->GetStaticMethodID(e, jb.double_class, "valueOf", "(D)Ljava/lang/Double;");
    jb.byte_of = (*e)->GetStaticMethodID(e, jb.byte_class, "valueOf", "(B)Ljava/lang/Byte;");
    jb.boolean_value = (*e)->GetMethodID(e, jb.boolean, "booleanValue", "()Z");
    jb.char_value = (*e)->GetMethodID(e, jb.character, "charValue", "()C");
    jb.long_value = (*e)->GetMethodID(e, jb.number, "longValue", "()J");
    jb.double_value = (*e)->GetMethodID(e, jb.number, "doubleValue", "()D");
    return !(*e)->ExceptionCheck(e);
}

/* The static method `name` of cljn.bridge.Invoke with JNI signature `sig`. */
static jmethodID jb_invoke_method(const char *name, const char *sig) {
    return (*jb.env)->GetStaticMethodID(jb.env, jb.invoke, name, sig);
}

/* A global reference to the static Object field `name` of Invoke, or NULL
 * with a pending exception. */
static jobject jb_invoke_constant(const char *name) {
    JNIEnv *e = jb.env;
    jfieldID f = (*e)->GetStaticFieldID(e, jb.invoke, name, "Ljava/lang/Object;");
    return f ? (*e)->NewGlobalRef(e, (*e)->GetStaticObjectField(e, jb.invoke, f)) : NULL;
}

/* Define cljn.bridge.Invoke in the system class loader and cache its methods;
 * false on a pending exception. */
static int jb_define_invoke(void) {
    JNIEnv *e = jb.env;
    jclass loader_class = (*e)->FindClass(e, "java/lang/ClassLoader");
    jmethodID system = (*e)->GetStaticMethodID(e, loader_class, "getSystemClassLoader",
                                               "()Ljava/lang/ClassLoader;");
    jobject loader = (*e)->CallStaticObjectMethod(e, loader_class, system);
    jclass local = (*e)->DefineClass(e, "cljn/bridge/Invoke", loader,
                                     (const jbyte *)cljn_bridge_class, cljn_bridge_class_len);
    if (!local) {
        return 0;
    }
    jb.invoke = (jclass)(*e)->NewGlobalRef(e, local);
    jb.construct = jb_invoke_method("construct",
                                    "(Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;");
    jb.call = jb_invoke_method("call",
        "(Ljava/lang/Object;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;");
    jb.call_static = jb_invoke_method("callStatic",
        "(Ljava/lang/String;Ljava/lang/String;[Ljava/lang/Object;)Ljava/lang/Object;");
    jb.field = jb_invoke_method("field", "(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/Object;");
    jb.is_instance = jb_invoke_method("isInstance", "(Ljava/lang/String;Ljava/lang/Object;)Z");
    jb.print_form = jb_invoke_method("printForm", "(Ljava/lang/Object;Z)Ljava/lang/String;");
    jb.take_ambiguity = jb_invoke_method("takeAmbiguity", "()[Ljava/lang/String;");
    jb.class_name = jb_invoke_method("className", "(Ljava/lang/Object;)Ljava/lang/String;");
    jb.collection = jb_invoke_method("collection",
                                     "(ILjava/lang/Object;Ljava/lang/Object;)Ljava/lang/Object;");
    jb.items = jb_invoke_method("items", "(Ljava/lang/Object;I)[Ljava/lang/Object;");
    jb.equiv = jb_invoke_method("equiv", "(Ljava/lang/Object;Ljava/lang/Object;)Z");
    jb.compare = jb_invoke_method("compare", "(Ljava/lang/Object;Ljava/lang/Object;)I");
    jb.integer_key = jb_invoke_method("integerKey", "(Ljava/lang/Object;)Ljava/lang/Long;");
    jb.hasheq = jb_invoke_method("hasheq", "(Ljava/lang/Object;)I");
    jb.class_for = jb_invoke_method("classFor", "(Ljava/lang/String;)Ljava/lang/Class;");
    jb.name_of = jb_invoke_method("nameOf", "(Ljava/lang/Class;)Ljava/lang/String;");
    jb.unsupported = jb_invoke_constant("UNSUPPORTED");
    jb.missing = jb.unsupported ? jb_invoke_constant("MISSING") : NULL;
    return !(*e)->ExceptionCheck(e);
}

/* JNI_CreateJavaVM from libjvm; throws :jvm-unavailable. */
static JbCreateVm jb_load_libjvm(void) {
    char path[4096];
    const char *lib = getenv("CLJN_JVM_LIB");
    if (!lib) {
        const char *home = getenv("JAVA_HOME");
        if (!home) {
            jb_throw("jvm-unavailable", "JVM não encontrada: defina JAVA_HOME ou CLJN_JVM_LIB");
        }
        snprintf(path, sizeof path, "%s/lib/server/libjvm.so", home);
        lib = path;
    }
    void *handle = dlopen(lib, RTLD_NOW | RTLD_GLOBAL);
    if (!handle) {
        jb_throw("jvm-unavailable", dlerror());
    }
    JbCreateVm create;
    /* SAFETY: POSIX guarantees that a dlsym result converts to a function pointer. */
    *(void **)(&create) = dlsym(handle, "JNI_CreateJavaVM");
    if (!create) {
        jb_throw("jvm-unavailable", "libjvm sem JNI_CreateJavaVM");
    }
    return create;
}

/* Create the JVM with the classpath option `classpath_option` ("" for none);
 * throws :jvm-unavailable. */
static JNIEnv *jb_create_vm(JbCreateVm create, char *classpath_option) {
    char reduce_signals[] = "-Xrs";
    JavaVMOption options[2] = {{.optionString = reduce_signals}, {.optionString = classpath_option}};
    JavaVMInitArgs args = {.version = JNI_VERSION_10,
                           .nOptions = classpath_option[0] ? 2 : 1,
                           .options = options,
                           .ignoreUnrecognized = JNI_FALSE};
    JavaVM *vm;
    JNIEnv *env;
    if (create(&vm, (void **)&env, &args) != JNI_OK) {
        jb_throw("jvm-unavailable", "falha ao criar a JVM");
    }
    return env;
}

/* Load and create the JVM on first use, then define the bridge class.
 * Idempotent; throws :jvm-unavailable. */
static void jb_start(void) {
    if (jb.env) {
        return;
    }
    JbCreateVm create = jb_load_libjvm();
    const char *classpath = getenv("CLJN_JVM_CLASSPATH");
    if (!classpath) {
        classpath = cljn_jvm_classpath;
    }
    char option[8192] = "";
    if (classpath[0]) {
        snprintf(option, sizeof option, "-Djava.class.path=%s", classpath);
    }
    JNIEnv *env = jb_create_vm(create, option);
    /* libjava calls setlocale(LC_ALL, ""), which would make the runtime print
     * doubles with the process LC_NUMERIC ("12,5.0" under pt_BR). The runtime
     * never sets a locale, so restore the C numeric conventions it assumes;
     * Java keeps the Locale it read at startup (#607). */
    setlocale(LC_NUMERIC, "C");
    jb.env = env;
    if (!jb_define_invoke() || !jb_cache_classes() || !jb_cache_boxing()) {
        (*env)->ExceptionDescribe(env);
        jb.env = NULL;
        jb_throw("jvm-unavailable", "falha ao preparar a ponte cljn.bridge.Invoke");
    }
}

/* A local Java String with the text of native string `s`. Allocates a
 * temporary unit buffer, freed before return. */
static jstring jb_string(Value s) {
    Str *str = (Str *)s;
    uint16_t *units = (uint16_t *)xalloc((str->len + 1) * sizeof(uint16_t));
    size_t n = jb_utf16_from_wtf8((const unsigned char *)str->data, str->len, units);
    jstring out = (*jb.env)->NewString(jb.env, (const jchar *)units, (jsize)n);
    free(units);
    return out;
}

/* A malloc'ed WTF-8 copy of Java string `s`; its length goes to `*len`.
 * The caller frees the result. */
static char *jb_text(jstring s, size_t *len) {
    jsize n = (*jb.env)->GetStringLength(jb.env, s);
    const jchar *units = (*jb.env)->GetStringChars(jb.env, s, NULL);
    char *out = (char *)xalloc((size_t)n * 3 + 1);
    *len = jb_wtf8_from_utf16((const uint16_t *)units, (size_t)n, out);
    (*jb.env)->ReleaseStringChars(jb.env, s, units);
    return out;
}

/* Operand position of the receiver in JbBad.index. */
#define JB_RECEIVER (-1)

/* The first bridge operand without a Java counterpart (#594): its position
 * (JB_RECEIVER, or the 0-based argument index) and its native type name. */
typedef struct {
    int found;
    long index;
    const char *native_type;
} JbBad;

/* Native type name of a value without a Java counterpart, as reported in
 * :native-type. Does not allocate. */
static const char *jb_native_type(Value v) {
    if (v == EMPTY) return "list";
    if (IS_CHAR(v)) return "char";
    switch (obj_type(v)) {
        case T_CONS: return "seq";
        case T_FN: return "fn";
        case T_KW: return "keyword";
        case T_SYM: return "symbol";
        case T_VEC: return "vector";
        case T_MAP: case T_HMAP: case T_SMAP: return "map";
        case T_SET: case T_HSET: case T_SSET: return "set";
        case T_RECORD: return "record";
        case T_TVEC: case T_TBOX: return "transient";
        case T_BYTES: return "bytes";
        case T_REF: return "ref";
        case T_SBUILDER: return "string-builder";
        case T_HOST: return "host-object";
        case T_READER: return "reader";
        case T_WRITER: return "writer";
        default: return "value";
    }
}

/* Record operand `index` holding `v` as unsupported unless one already is. */
static void jb_mark_bad(JbBad *bad, long index, Value v) {
    if (bad->found) return;
    bad->found = 1;
    bad->index = index;
    bad->native_type = jb_native_type(v);
}

/* Throw {:kind :jvm-unsupported-value :message m :index i :native-type t} for
 * `bad`; the receiver's :index is :receiver. Allocates; never returns. */
static void jb_throw_unsupported(const JbBad *bad) {
    char message[128];
    if (bad->index == JB_RECEIVER) {
        snprintf(message, sizeof message, "receptor sem equivalente Java na ponte (%s)",
                 bad->native_type);
    } else {
        snprintf(message, sizeof message, "argumento %ld sem equivalente Java na ponte (%s)",
                 bad->index, bad->native_type);
    }
    maybe_gc();
    gc_disabled++;
    Value m = cljn_map_alloc(4);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("jvm-unsupported-value", 21));
    cljn_map_set(m, 1, cljn_kw("message", 7), cljn_str_from(message, (long)strlen(message)));
    cljn_map_set(m, 2, cljn_kw("index", 5),
                 bad->index == JB_RECEIVER ? cljn_kw("receiver", 8) : MK_FIX(bad->index));
    cljn_map_set(m, 3, cljn_kw("native-type", 11),
                 cljn_kw(bad->native_type, (long)strlen(bad->native_type)));
    gc_disabled--;
    cljn_throw(m);
}

/* A local Java reference for native `v`, operand `index`; records `bad` for a
 * value without a Java counterpart. */
static jobject jb_to_java(Value v, JbBad *bad, long index) {
    JNIEnv *e = jb.env;
    if (v == NIL) {
        return NULL;
    }
    if (v == TRUEV || v == FALSEV) {
        return (*e)->CallStaticObjectMethod(e, jb.boolean, jb.boolean_of, v == TRUEV);
    }
    if (IS_FIX(v)) {
        return (*e)->CallStaticObjectMethod(e, jb.long_class, jb.long_of, (jlong)FIX(v));
    }
    if (IS_CHAR(v) && CHAR_CP(v) <= 0xFFFF) {
        return (*e)->CallStaticObjectMethod(e, jb.character, jb.char_of, (jchar)CHAR_CP(v));
    }
    if (IS_BYTE(v)) {
        return (*e)->CallStaticObjectMethod(e, jb.byte_class, jb.byte_of, (jbyte)BYTE_VAL(v));
    }
    switch (obj_type(v)) {
        case T_STR:
        case T_KW: /* its text, namespace included, without the colon (#596) */
            return jb_string(v);
        case T_BYTES: {
            Bytes *b = (Bytes *)v;
            jbyteArray a = (*e)->NewByteArray(e, (jsize)b->len);
            (*e)->SetByteArrayRegion(e, a, 0, (jsize)b->len, (const jbyte *)b->data);
            return a;
        }
        case T_FLOAT:
            return (*e)->CallStaticObjectMethod(e, jb.double_class, jb.double_of, ((Float *)v)->d);
        case T_JAVA:
            return (*e)->NewLocalRef(e, (jobject)((JavaHandle *)v)->ref);
        case T_SYM: { /* a class name symbol is its Class (#604) */
            jobject c = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.class_for, jb_string(v));
            if (!c) {
                jb_mark_bad(bad, index, v);
            }
            return c;
        }
        default:
            jb_mark_bad(bad, index, v);
            return NULL;
    }
}

/* Object[] of payload items from index `from`; records `bad` on the first item
 * without a Java counterpart, numbered from 0 at `from`, and stops there.
 * GC: reads `payload` without allocating native values. */
static jobjectArray jb_args(Value payload, long from, JbBad *bad) {
    long n = FIX(cljn_count(payload));
    jobjectArray out = (*jb.env)->NewObjectArray(jb.env, (jsize)(n - from), jb.object, NULL);
    for (long i = from; i < n && !bad->found; i++) {
        jobject item = jb_to_java(cljn_nth(payload, MK_FIX(i)), bad, i - from);
        (*jb.env)->SetObjectArrayElement(jb.env, out, (jsize)(i - from), item);
    }
    return out;
}

/* A new handle owning a global reference to `o`. GC: allocates once. */
static Value jb_handle(jobject o) {
    JavaHandle *h = (JavaHandle *)obj_alloc(sizeof(JavaHandle), T_JAVA);
    h->ref = (*jb.env)->NewGlobalRef(jb.env, o);
    return (Value)h;
}

/* Whether `o` is a boxed integral number (Long, Integer, Short, Byte). */
static int jb_integral(jobject o) {
    JNIEnv *e = jb.env;
    return (*e)->IsInstanceOf(e, o, jb.long_class) || (*e)->IsInstanceOf(e, o, jb.integer)
        || (*e)->IsInstanceOf(e, o, jb.short_class) || (*e)->IsInstanceOf(e, o, jb.byte_class);
}

/* The native value of Java result `o`: nil, a copied scalar, string or byte
 * array (#596), or a new handle (also for longs outside the fixnum range).
 * GC: allocates at most once. */
static Value jb_to_native(jobject o) {
    JNIEnv *e = jb.env;
    if (!o) {
        return NIL;
    }
    if ((*e)->IsInstanceOf(e, o, jb.string)) {
        size_t len;
        char *text = jb_text((jstring)o, &len);
        Value s = cljn_str_from(text, (long)len);
        free(text);
        return s;
    }
    if ((*e)->IsInstanceOf(e, o, jb.boolean)) {
        return (*e)->CallBooleanMethod(e, o, jb.boolean_value) ? TRUEV : FALSEV;
    }
    if ((*e)->IsInstanceOf(e, o, jb.character)) {
        return MK_CHAR((*e)->CallCharMethod(e, o, jb.char_value));
    }
    if ((*e)->IsInstanceOf(e, o, jb.double_class) || (*e)->IsInstanceOf(e, o, jb.float_class)) {
        return mk_float((*e)->CallDoubleMethod(e, o, jb.double_value));
    }
    if (jb_integral(o)) {
        jlong n = (*e)->CallLongMethod(e, o, jb.long_value);
        if (n >= FIXNUM_MIN && n <= FIXNUM_MAX) {
            return MK_FIX(n);
        }
    }
    if ((*e)->IsInstanceOf(e, o, jb.class_class)) { /* its name symbol (#604) */
        size_t len;
        char *name = jb_text((jstring)(*e)->CallStaticObjectMethod(e, jb.invoke, jb.name_of, o), &len);
        Value sym = cljn_sym(name, (long)len);
        free(name);
        return sym;
    }
    if ((*e)->IsInstanceOf(e, o, jb.byte_array)) {
        jsize n = (*e)->GetArrayLength(e, (jarray)o);
        Value bytes = bytes_alloc(n);
        (*e)->GetByteArrayRegion(e, (jbyteArray)o, 0, n, (jbyte *)((Bytes *)bytes)->data);
        return bytes;
    }
    return jb_handle(o);
}

/* A local Java String for native string `v`, or NULL when `v` is not one. */
static jstring jb_name(Value v) {
    return obj_type(v) == T_STR ? jb_string(v) : NULL;
}

/* Opcodes of `__cljn-jvm` served here. ABI: clojure-analyzer jvm_interop.rs
 * JvmOp; 5 and the non-handle case of 6 are answered by cljn_jvm itself. */
enum { JB_NEW = 0, JB_CALL = 1, JB_STATIC = 2, JB_FIELD = 3 };

/* Copy Java's writes to the byte array arguments `args` (payload items from
 * `from`) back into their native byte arrays (#596), so APIs that fill an array
 * argument work. A pending Java throwable is kept and rethrown afterwards: the
 * writes Java made before throwing stay visible, as on the JVM. GC: does not
 * allocate native values. O(arguments + bytes copied). */
static void jb_write_back(Value payload, long from, jobjectArray args) {
    JNIEnv *e = jb.env;
    jthrowable pending = (*e)->ExceptionOccurred(e);
    (*e)->ExceptionClear(e);
    long n = FIX(cljn_count(payload));
    for (long i = from; i < n; i++) {
        Value v = cljn_nth(payload, MK_FIX(i));
        if (obj_type(v) == T_BYTES) {
            Bytes *b = (Bytes *)v;
            jobject a = (*e)->GetObjectArrayElement(e, args, (jsize)(i - from));
            (*e)->GetByteArrayRegion(e, (jbyteArray)a, 0, (jsize)b->len, (jbyte *)b->data);
            (*e)->DeleteLocalRef(e, a);
        }
    }
    if (pending) {
        (*e)->Throw(e, pending);
    }
}

/* Run member operation `opcode` (0–3) in the current local frame and return its
 * Java result. Converts the receiver and every argument first: when one has no
 * Java counterpart it records `bad` and returns NULL without running Java
 * (#594). */
static jobject jb_member(long opcode, Value subject, Value payload, JbBad *bad) {
    JNIEnv *e = jb.env;
    jobject target = opcode == JB_CALL ? jb_to_java(subject, bad, JB_RECEIVER) : NULL;
    jobjectArray args = opcode == JB_FIELD ? NULL
                                           : jb_args(payload, opcode == JB_NEW ? 0 : 1, bad);
    if (bad->found) return NULL;
    jstring member = opcode == JB_NEW ? NULL : jb_name(cljn_nth(payload, MK_FIX(0)));
    jobject result;
    switch (opcode) {
        case JB_NEW:
            result = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.construct, jb_name(subject), args);
            break;
        case JB_CALL:
            result = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.call, target, member, args);
            break;
        case JB_STATIC:
            result = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.call_static, jb_name(subject),
                                                  member, args);
            break;
        default:
            return (*e)->CallStaticObjectMethod(e, jb.invoke, jb.field, jb_name(subject), member);
    }
    jb_write_back(payload, opcode == JB_NEW ? 0 : 1, args);
    return result;
}

/* `(instance? class x)` through the bridge, for opcodes 4 and 6; records `bad`
 * without calling Java when `x` has no Java counterpart. */
static int jb_instance(Value subject, Value payload, JbBad *bad) {
    jobject x = jb_to_java(cljn_nth(payload, MK_FIX(0)), bad, 0);
    if (bad->found) return 0;
    return (*jb.env)->CallStaticBooleanMethod(jb.env, jb.invoke, jb.is_instance, jb_name(subject), x)
        ? 1 : 0;
}

/* Native string of element `i` of Java string array `a`. Allocates once. */
static Value jb_string_at(jobjectArray a, jsize i) {
    jstring s = (jstring)(*jb.env)->GetObjectArrayElement(jb.env, a, i);
    size_t len;
    char *text = jb_text(s, &len);
    Value out = cljn_str_from(text, (long)len);
    free(text);
    (*jb.env)->DeleteLocalRef(jb.env, s);
    return out;
}

/*
 * The native error of an ambiguous overload (#598) from Invoke's record `a`:
 * class name, member, then the sorted candidate signatures. Builds
 * {:kind :jvm-ambiguous-member :message m :class c :member m :candidates [...]}.
 * GC: allocates in a no-GC region; the caller throws the result at once.
 */
static Value jb_ambiguity_error(jobjectArray a) {
    jsize n = (*jb.env)->GetArrayLength(jb.env, a);
    maybe_gc();
    gc_disabled++;
    Value cls = jb_string_at(a, 0);
    Value member = jb_string_at(a, 1);
    Value candidates = cljn_vec_empty();
    for (jsize i = 2; i < n; i++) candidates = cljn_vec_conj(candidates, jb_string_at(a, i));
    char message[512];
    snprintf(message, sizeof message, "sobrecarga ambígua de %.*s em %.*s",
             (int)((Str *)member)->len, ((Str *)member)->data, (int)((Str *)cls)->len,
             ((Str *)cls)->data);
    Value m = cljn_map_alloc(5);
    cljn_map_set(m, 0, cljn_kw("kind", 4), cljn_kw("jvm-ambiguous-member", 20));
    cljn_map_set(m, 1, cljn_kw("message", 7), cljn_str_from(message, (long)strlen(message)));
    cljn_map_set(m, 2, cljn_kw("class", 5), cls);
    cljn_map_set(m, 3, cljn_kw("member", 6), member);
    cljn_map_set(m, 4, cljn_kw("candidates", 10), candidates);
    gc_disabled--;
    return m;
}

/* Rethrow the pending Java throwable as its handle, or the native ambiguity
 * error when Invoke recorded one (#598), after popping the frame. */
static void jb_rethrow_pending(void) {
    JNIEnv *e = jb.env;
    jthrowable thrown = (*e)->ExceptionOccurred(e);
    (*e)->ExceptionClear(e);
    jobjectArray ambiguity =
        (jobjectArray)(*e)->CallStaticObjectMethod(e, jb.invoke, jb.take_ambiguity);
    Value h = ambiguity ? jb_ambiguity_error(ambiguity) : jb_handle(thrown);
    (*e)->PopLocalFrame(e, NULL);
    cljn_throw(h);
}

/*
 * jvm_hooks.op: bridge operation `opcode` (0–4, or 6 on a handle) for
 * cljn_jvm. Starts the JVM on first use. Throws a Java throwable as its handle,
 * :jvm-unsupported-value, before any Java runs, for an operand without a Java
 * counterpart (with its :index and :native-type, #594), and
 * :jvm-unavailable when the JVM cannot start. GC: see the fragment header.
 */
static Value jb_op(Value opcode, Value subject, Value payload) {
    jb_start();
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, JB_LOCAL_FRAME);
    JbBad bad = {0, 0, NULL};
    long op = FIX(opcode);
    int instance = op > JB_FIELD ? jb_instance(subject, payload, &bad) : 0;
    jobject result = op > JB_FIELD ? NULL : jb_member(op, subject, payload, &bad);
    if (bad.found) {
        (*e)->ExceptionClear(e);
        (*e)->PopLocalFrame(e, NULL);
        jb_throw_unsupported(&bad);
    }
    if ((*e)->ExceptionCheck(e)) {
        jb_rethrow_pending();
    }
    Value out = op > JB_FIELD ? (instance ? TRUEV : FALSEV) : jb_to_native(result);
    (*e)->PopLocalFrame(e, NULL);
    return out;
}

/*
 * jvm_hooks.collection: `count`, `get`, `nth`, `contains?` or `empty?` (`op`,
 * the JAVA_* operations of 00_types.c) of the object `ref`, through
 * Invoke.collection (#600). Returns `not_found` for an absent key or index
 * and MNODEKEY when the object has no matching interface. A `key` without a
 * Java counterpart is :jvm-unsupported-value; a Java throwable is rethrown as
 * its handle. GC: the caller roots `key` and `not_found`; allocates only the
 * converted result.
 */
static Value jb_collection(int op, void *ref, Value key, Value not_found) {
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, JB_LOCAL_FRAME);
    JbBad bad = {0, 0, NULL};
    jobject k = jb_to_java(key, &bad, 0);
    if (bad.found) {
        (*e)->ExceptionClear(e);
        (*e)->PopLocalFrame(e, NULL);
        jb_throw_unsupported(&bad);
    }
    jobject r = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.collection, (jint)op, (jobject)ref, k);
    if ((*e)->ExceptionCheck(e)) {
        jb_rethrow_pending();
    }
    Value out = (*e)->IsSameObject(e, r, jb.unsupported) ? MNODEKEY
              : (*e)->IsSameObject(e, r, jb.missing)     ? not_found
                                                          : jb_to_native(r);
    (*e)->PopLocalFrame(e, NULL);
    return out;
}

/* The native value of element `i` of Java array `a`, in its own local frame. */
static Value jb_element(jobjectArray a, jsize i) {
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, JB_LOCAL_FRAME);
    Value v = jb_to_native((*e)->GetObjectArrayElement(e, a, i));
    (*e)->PopLocalFrame(e, NULL);
    return v;
}

/* A native list of the elements of `a`, or of `[k v]` vectors of its
 * alternating keys and values when `pairs`. GC: the list and each converted
 * element stay rooted while the next allocates. O(length of a). */
static Value jb_list_from(jobjectArray a, int pairs) {
    jsize step = pairs ? 2 : 1;
    cljn_gc_push(EMPTY);
    for (jsize i = (*jb.env)->GetArrayLength(jb.env, a) - step; i >= 0; i -= step) {
        cljn_gc_push(jb_element(a, i));
        if (pairs) {
            Value v = jb_element(a, i + 1);
            gc_stack[gc_sp - 1] = cljn_vec_pair(gc_stack[gc_sp - 1], v);
        }
        Value list = cljn_cons(gc_stack[gc_sp - 1], gc_stack[gc_sp - 2]);
        cljn_gc_popn(1);
        gc_stack[gc_sp - 1] = list;
    }
    Value list = gc_stack[gc_sp - 1];
    cljn_gc_popn(1);
    return list;
}

/*
 * jvm_hooks.items: a native list of the first `limit` items (all when
 * negative) of the object `ref` (#599), through Invoke.items: the elements of
 * an Iterable, or `[k v]` vectors of a Map's entries. MNODEKEY when the object
 * is neither. A Java throwable is rethrown as its handle. GC: allocates the
 * list and the converted items.
 */
static Value jb_items(void *ref, long limit) {
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, JB_LOCAL_FRAME);
    jobjectArray items = (jobjectArray)(*e)->CallStaticObjectMethod(e, jb.invoke, jb.items,
                                                                    (jobject)ref, (jint)limit);
    if ((*e)->ExceptionCheck(e)) {
        jb_rethrow_pending();
    }
    Value out = items ? jb_list_from(items, (*e)->IsInstanceOf(e, (jobject)ref, jb.map_class))
                      : MNODEKEY;
    (*e)->PopLocalFrame(e, NULL);
    return out;
}

/* The hash of Java object `x` consistent with Invoke.equiv (#601): an integer
 * that fits a fixnum hashes as that native fixnum, so a BigInteger 5 and the
 * native 5 share a bucket; anything else through Invoke.hasheq. */
static int64_t jb_hash(jobject x) {
    JNIEnv *e = jb.env;
    jobject key = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.integer_key, x);
    if (key && !(*e)->ExceptionCheck(e)) {
        jlong n = (*e)->CallLongMethod(e, key, jb.long_value);
        if (n >= FIXNUM_MIN && n <= FIXNUM_MAX) {
            return cljn_hash(MK_FIX(n));
        }
    }
    return (uint32_t)(*e)->CallStaticIntMethod(e, jb.invoke, jb.hasheq, x);
}

/*
 * jvm_hooks.relate: relation `op` (the JAVA_EQUIV … JAVA_COMPARE of 00_types.c)
 * of `a` and `b`, at least one a handle, through Invoke (#601): `=` (1 or 0),
 * `identical?` (IsSameObject), the hash of `a`, or `compare`. A native operand
 * without a Java counterpart is never equal, and is :jvm-unsupported-value for
 * `compare`; a Java throwable, such as the ClassCastException of a
 * non-Comparable object, is rethrown as its handle. GC: allocates a native
 * value only to throw.
 */
static int64_t jb_relate(int op, Value a, Value b) {
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, JB_LOCAL_FRAME);
    JbBad bad = {0, 0, NULL};
    jobject x = jb_to_java(a, &bad, 0);
    jobject y = op == JAVA_HASH ? NULL : jb_to_java(b, &bad, 1);
    if (bad.found) {
        (*e)->PopLocalFrame(e, NULL);
        if (op == JAVA_COMPARE) {
            jb_throw_unsupported(&bad);
        }
        return 0;
    }
    int64_t r;
    switch (op) {
        case JAVA_EQUIV: r = (*e)->CallStaticBooleanMethod(e, jb.invoke, jb.equiv, x, y); break;
        case JAVA_SAME: r = (*e)->IsSameObject(e, x, y); break;
        case JAVA_HASH: r = jb_hash(x); break;
        default: r = (*e)->CallStaticIntMethod(e, jb.invoke, jb.compare, x, y); break;
    }
    if ((*e)->ExceptionCheck(e)) {
        jb_rethrow_pending();
    }
    (*e)->PopLocalFrame(e, NULL);
    return r;
}

/* jvm_hooks.release: drop the global reference of a swept handle. */
static void jb_release(void *ref) {
    if (jb.env) {
        (*jb.env)->DeleteGlobalRef(jb.env, (jobject)ref);
    }
}

/* Append the result of the Invoke call just made, Java string `text`, to print
 * buffer `sb`; `fallback` when that call threw or returned null. */
static void jb_write_result(SB *sb, jobject text, const char *fallback) {
    JNIEnv *e = jb.env;
    if ((*e)->ExceptionCheck(e) || !text) {
        (*e)->ExceptionClear(e);
        sb_str(sb, fallback);
        return;
    }
    size_t len;
    char *bytes = jb_text((jstring)text, &len);
    sb_write(sb, bytes, len);
    free(bytes);
}

/* jvm_hooks.write: the `str` (toString) or `#object[...]` text of a handle into
 * print buffer `sb`. A throwing toString prints #object[?]. */
static void jb_write(void *sb, void *ref, int mode) {
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, JB_LOCAL_FRAME);
    jboolean readably = (jboolean)(mode != PRINT_STR);
    jobject text = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.print_form, (jobject)ref, readably);
    jb_write_result((SB *)sb, text, "#object[?]");
    (*e)->PopLocalFrame(e, NULL);
}

/* jvm_hooks.class_name: the binary class name of a handle into print buffer
 * `sb` (#602). */
static void jb_class_name(void *sb, void *ref) {
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, JB_LOCAL_FRAME);
    jobject name = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.class_name, (jobject)ref);
    jb_write_result((SB *)sb, name, "?");
    (*e)->PopLocalFrame(e, NULL);
}

/* Install the bridge hooks before main. */
__attribute__((constructor)) static void jb_install(void) {
    jvm_hooks.op = jb_op;
    jvm_hooks.release = jb_release;
    jvm_hooks.write = jb_write;
    jvm_hooks.class_name = jb_class_name;
    jvm_hooks.collection = jb_collection;
    jvm_hooks.items = jb_items;
    jvm_hooks.relate = jb_relate;
}
