/*
 * Generic JVM bridge (ADR-0024 amendment, spike #437). SPIKE CODE: not a
 * product contract and not part of RUNTIME_C.
 *
 * A build with CLJN_JVM_INTEROP appends this fragment, preceded by the bytes of
 * cljn/bridge/Invoke.class (`cljn_bridge_class`, `cljn_bridge_class_len`), to
 * the runtime translation unit. Before main it installs `jvm_hooks`; the JVM is
 * loaded with dlopen and created only by the first bridge operation.
 *
 * - libjvm: $CLJN_JVM_LIB, else $JAVA_HOME/lib/server/libjvm.so.
 * - Classpath: $CLJN_JVM_CLASSPATH (the spike's stand-in for the lock).
 * - Values: nil, booleans, fixnums, doubles, characters and strings are copied;
 *   a T_JAVA handle passes its reference; anything else is an error. Java
 *   results that are not those scalars become new handles.
 * - Exceptions: a Java throwable is rethrown natively as a handle of itself.
 *
 * GC: every Java reference a handle owns is a JNI global reference, released
 * by the sweep (jb_release). Local references live in one JNI local frame per
 * operation, popped before any native throw (longjmp) leaves it.
 * Single-threaded (ADR-0023): only the thread that created the JVM uses `jb.env`.
 */
#include <dlfcn.h>
#include <jni.h>

typedef jint (*JbCreateVm)(JavaVM **, void **, void *);

static struct {
    JNIEnv *env;
    jclass invoke, boolean, character, number, string, long_class, double_class;
    jmethodID construct, call, call_static, field, is_instance, print_form;
    jmethodID boolean_of, char_of, long_of, double_of;
    jmethodID boolean_value, char_value, long_value, double_value;
} jb;

/* Throw {:kind kind :message message}; never returns. */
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

/* Cache the boxing classes and methods the conversions use. */
static int jb_cache_boxes(void) {
    JNIEnv *e = jb.env;
    jb.boolean = jb_class("java/lang/Boolean");
    jb.character = jb_class("java/lang/Character");
    jb.number = jb_class("java/lang/Number");
    jb.string = jb_class("java/lang/String");
    jb.long_class = jb_class("java/lang/Long");
    jb.double_class = jb_class("java/lang/Double");
    if (!jb.boolean || !jb.character || !jb.number || !jb.string) return 0;
    jb.boolean_of = (*e)->GetStaticMethodID(e, jb.boolean, "valueOf", "(Z)Ljava/lang/Boolean;");
    jb.char_of = (*e)->GetStaticMethodID(e, jb.character, "valueOf", "(C)Ljava/lang/Character;");
    jb.long_of = (*e)->GetStaticMethodID(e, jb.long_class, "valueOf", "(J)Ljava/lang/Long;");
    jb.double_of = (*e)->GetStaticMethodID(e, jb.double_class, "valueOf", "(D)Ljava/lang/Double;");
    jb.boolean_value = (*e)->GetMethodID(e, jb.boolean, "booleanValue", "()Z");
    jb.char_value = (*e)->GetMethodID(e, jb.character, "charValue", "()C");
    jb.long_value = (*e)->GetMethodID(e, jb.number, "longValue", "()J");
    jb.double_value = (*e)->GetMethodID(e, jb.number, "doubleValue", "()D");
    return !(*e)->ExceptionCheck(e);
}

/* Define cljn.bridge.Invoke in the system class loader and cache its methods. */
static int jb_define_invoke(void) {
    JNIEnv *e = jb.env;
    jclass loader_class = (*e)->FindClass(e, "java/lang/ClassLoader");
    jmethodID system = (*e)->GetStaticMethodID(e, loader_class, "getSystemClassLoader",
                                               "()Ljava/lang/ClassLoader;");
    jobject loader = (*e)->CallStaticObjectMethod(e, loader_class, system);
    jclass local = (*e)->DefineClass(e, "cljn/bridge/Invoke", loader,
                                     (const jbyte *)cljn_bridge_class, cljn_bridge_class_len);
    if (!local) return 0;
    jb.invoke = (jclass)(*e)->NewGlobalRef(e, local);
    const char *obj = "Ljava/lang/Object;", *str = "Ljava/lang/String;";
    char sig[160];
    snprintf(sig, sizeof sig, "(%s[%s)%s", str, obj, obj);
    jb.construct = (*e)->GetStaticMethodID(e, jb.invoke, "construct", sig);
    snprintf(sig, sizeof sig, "(%s%s[%s)%s", obj, str, obj, obj);
    jb.call = (*e)->GetStaticMethodID(e, jb.invoke, "call", sig);
    snprintf(sig, sizeof sig, "(%s%s[%s)%s", str, str, obj, obj);
    jb.call_static = (*e)->GetStaticMethodID(e, jb.invoke, "callStatic", sig);
    snprintf(sig, sizeof sig, "(%s%s)%s", str, str, obj);
    jb.field = (*e)->GetStaticMethodID(e, jb.invoke, "field", sig);
    snprintf(sig, sizeof sig, "(%s%s)Z", str, obj);
    jb.is_instance = (*e)->GetStaticMethodID(e, jb.invoke, "isInstance", sig);
    snprintf(sig, sizeof sig, "(%sZ)%s", obj, str);
    jb.print_form = (*e)->GetStaticMethodID(e, jb.invoke, "printForm", sig);
    return !(*e)->ExceptionCheck(e);
}

/* Load libjvm and create the JVM on first use; throws :jvm-unavailable. */
static void jb_start(void) {
    if (jb.env) return;
    const char *lib = getenv("CLJN_JVM_LIB");
    char path[4096];
    if (!lib) {
        const char *home = getenv("JAVA_HOME");
        if (!home) jb_throw("jvm-unavailable", "JVM não encontrada: defina JAVA_HOME ou CLJN_JVM_LIB");
        snprintf(path, sizeof path, "%s/lib/server/libjvm.so", home);
        lib = path;
    }
    void *handle = dlopen(lib, RTLD_NOW | RTLD_GLOBAL);
    if (!handle) jb_throw("jvm-unavailable", dlerror());
    JbCreateVm create;
    /* SAFETY: POSIX guarantees dlsym results convert to function pointers. */
    *(void **)(&create) = dlsym(handle, "JNI_CreateJavaVM");
    if (!create) jb_throw("jvm-unavailable", "libjvm sem JNI_CreateJavaVM");
    char classpath[8192];
    snprintf(classpath, sizeof classpath, "-Djava.class.path=%s",
             getenv("CLJN_JVM_CLASSPATH") ? getenv("CLJN_JVM_CLASSPATH") : ".");
    JavaVMOption options[2] = {{.optionString = classpath}, {.optionString = "-Xrs"}};
    JavaVMInitArgs args = {.version = JNI_VERSION_10, .nOptions = 2, .options = options,
                           .ignoreUnrecognized = JNI_FALSE};
    JavaVM *vm;
    JNIEnv *env;
    if (create(&vm, (void **)&env, &args) != JNI_OK) jb_throw("jvm-unavailable", "falha ao criar a JVM");
    jb.env = env;
    if (!jb_define_invoke() || !jb_cache_boxes()) {
        (*env)->ExceptionDescribe(env);
        jb.env = NULL;
        jb_throw("jvm-unavailable", "falha ao preparar a ponte cljn.bridge.Invoke");
    }
}

/* Decode WTF-8 text into UTF-16 units; returns the unit count. `out` holds at
 * least `len` units, since no sequence yields more units than bytes. */
static jsize jb_utf16(const unsigned char *p, size_t len, jchar *out) {
    jsize n = 0;
    for (size_t i = 0; i < len;) {
        uint32_t c = p[i], extra = c >= 0xF0 ? 3 : c >= 0xE0 ? 2 : c >= 0xC0 ? 1 : 0;
        c = extra == 3 ? c & 0x07 : extra == 2 ? c & 0x0F : extra == 1 ? c & 0x1F : c;
        if (i + extra >= len) { out[n++] = 0xFFFD; break; } /* truncated sequence */
        for (uint32_t k = 1; k <= extra; k++) c = (c << 6) | (p[i + k] & 0x3F);
        i += extra + 1;
        if (c > 0xFFFF) {
            c -= 0x10000;
            out[n++] = (jchar)(0xD800 + (c >> 10));
            out[n++] = (jchar)(0xDC00 + (c & 0x3FF));
        } else {
            out[n++] = (jchar)c;
        }
    }
    return n;
}

/* A local Java String with the text of native string `s`. */
static jstring jb_string(Value s) {
    Str *str = (Str *)s;
    jchar *units = (jchar *)xalloc((str->len + 1) * sizeof(jchar));
    jsize n = jb_utf16((const unsigned char *)str->data, str->len, units);
    jstring out = (*jb.env)->NewString(jb.env, units, n);
    free(units);
    return out;
}

/* Encode UTF-16 `units` as WTF-8 into `out` (3 bytes per unit suffice);
 * returns the byte count. */
static size_t jb_wtf8(const jchar *units, jsize n, char *out) {
    size_t len = 0;
    for (jsize i = 0; i < n; i++) {
        uint32_t c = units[i];
        if (c >= 0xD800 && c < 0xDC00 && i + 1 < n && units[i + 1] >= 0xDC00 && units[i + 1] < 0xE000) {
            c = 0x10000 + ((c - 0xD800) << 10) + (units[++i] - 0xDC00);
        }
        if (c < 0x80) { out[len++] = (char)c; continue; }
        if (c < 0x800) { out[len++] = (char)(0xC0 | (c >> 6)); }
        else if (c < 0x10000) { out[len++] = (char)(0xE0 | (c >> 12)); out[len++] = (char)(0x80 | ((c >> 6) & 0x3F)); }
        else { out[len++] = (char)(0xF0 | (c >> 18)); out[len++] = (char)(0x80 | ((c >> 12) & 0x3F));
               out[len++] = (char)(0x80 | ((c >> 6) & 0x3F)); }
        out[len++] = (char)(0x80 | (c & 0x3F));
    }
    return len;
}

/* A malloc'ed WTF-8 copy of Java string `s` and its length in `*len`. */
static char *jb_text(jstring s, size_t *len) {
    jsize n = (*jb.env)->GetStringLength(jb.env, s);
    const jchar *units = (*jb.env)->GetStringChars(jb.env, s, NULL);
    char *out = (char *)xalloc((size_t)n * 3 + 1);
    *len = jb_wtf8(units, n, out);
    (*jb.env)->ReleaseStringChars(jb.env, s, units);
    return out;
}

/* A local Java reference for native `v`; sets `*bad` for unsupported values. */
static jobject jb_to_java(Value v, int *bad) {
    JNIEnv *e = jb.env;
    if (v == NIL) return NULL;
    if (v == TRUEV || v == FALSEV) return (*e)->CallStaticObjectMethod(e, jb.boolean, jb.boolean_of, v == TRUEV);
    if (IS_FIX(v)) return (*e)->CallStaticObjectMethod(e, jb.long_class, jb.long_of, (jlong)FIX(v));
    if (IS_CHAR(v) && CHAR_CP(v) <= 0xFFFF) {
        return (*e)->CallStaticObjectMethod(e, jb.character, jb.char_of, (jchar)CHAR_CP(v));
    }
    switch (obj_type(v)) {
        case T_STR: return jb_string(v);
        case T_FLOAT: return (*e)->CallStaticObjectMethod(e, jb.double_class, jb.double_of, ((Float *)v)->d);
        case T_JAVA: return (*e)->NewLocalRef(e, (jobject)((JavaHandle *)v)->ref);
        default: *bad = 1; return NULL;
    }
}

/* Object[] of payload items `from`..end; sets `*bad` on an unsupported item. */
static jobjectArray jb_args(Value payload, long from, int *bad) {
    long n = FIX(cljn_count(payload));
    jclass object = (*jb.env)->FindClass(jb.env, "java/lang/Object");
    jobjectArray out = (*jb.env)->NewObjectArray(jb.env, (jsize)(n - from), object, NULL);
    for (long i = from; i < n && !*bad; i++) {
        jobject item = jb_to_java(cljn_nth(payload, MK_FIX(i)), bad);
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

/* The native value of Java result `o`: scalars and strings copied, else a handle. */
static Value jb_to_native(jobject o) {
    JNIEnv *e = jb.env;
    if (!o) return NIL;
    if ((*e)->IsInstanceOf(e, o, jb.string)) {
        size_t len;
        char *text = jb_text((jstring)o, &len);
        Value s = cljn_str_from(text, (long)len);
        free(text);
        return s;
    }
    if ((*e)->IsInstanceOf(e, o, jb.boolean)) return (*e)->CallBooleanMethod(e, o, jb.boolean_value) ? TRUEV : FALSEV;
    if ((*e)->IsInstanceOf(e, o, jb.character)) return MK_CHAR((*e)->CallCharMethod(e, o, jb.char_value));
    if ((*e)->IsInstanceOf(e, o, jb.double_class) || (*e)->IsInstanceOf(e, o, (*e)->FindClass(e, "java/lang/Float"))) {
        return mk_float((*e)->CallDoubleMethod(e, o, jb.double_value));
    }
    if ((*e)->IsInstanceOf(e, o, jb.long_class) || (*e)->IsInstanceOf(e, o, (*e)->FindClass(e, "java/lang/Integer"))
        || (*e)->IsInstanceOf(e, o, (*e)->FindClass(e, "java/lang/Short"))
        || (*e)->IsInstanceOf(e, o, (*e)->FindClass(e, "java/lang/Byte"))) {
        jlong n = (*e)->CallLongMethod(e, o, jb.long_value);
        if (n >= FIXNUM_MIN && n <= FIXNUM_MAX) return MK_FIX(n);
    }
    return jb_handle(o);
}

/* A local Java String for native string `v`, or NULL when `v` is not one. */
static jstring jb_name(Value v) {
    return obj_type(v) == T_STR ? jb_string(v) : NULL;
}

/* Run operation `opcode` inside the current local frame; returns its Java
 * result, and `*boolean` for the instance? opcodes. */
static jobject jb_dispatch(long opcode, Value subject, Value payload, int *bad, int *boolean) {
    JNIEnv *e = jb.env;
    switch (opcode) {
        case 0: return (*e)->CallStaticObjectMethod(e, jb.invoke, jb.construct, jb_name(subject), jb_args(payload, 0, bad));
        case 1: {
            jobject target = jb_to_java(subject, bad);
            jstring member = jb_name(cljn_nth(payload, MK_FIX(0)));
            return (*e)->CallStaticObjectMethod(e, jb.invoke, jb.call, target, member, jb_args(payload, 1, bad));
        }
        case 2: {
            jstring member = jb_name(cljn_nth(payload, MK_FIX(0)));
            return (*e)->CallStaticObjectMethod(e, jb.invoke, jb.call_static, jb_name(subject), member,
                                                jb_args(payload, 1, bad));
        }
        case 3: return (*e)->CallStaticObjectMethod(e, jb.invoke, jb.field, jb_name(subject),
                                                    jb_name(cljn_nth(payload, MK_FIX(0))));
        default: {
            jobject x = jb_to_java(cljn_nth(payload, MK_FIX(0)), bad);
            *boolean = (*e)->CallStaticBooleanMethod(e, jb.invoke, jb.is_instance, jb_name(subject), x) ? 1 : 0;
            return NULL;
        }
    }
}

/* jvm_hooks.op: one bridge operation (see cljn_jvm in 98_host_objects.c).
 * Throws a Java throwable as its handle and :jvm-unsupported-value for a
 * native value without a Java counterpart. */
static Value jb_op(Value opcode, Value subject, Value payload) {
    jb_start();
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, 64);
    int bad = 0, boolean = -1;
    jobject result = jb_dispatch(FIX(opcode), subject, payload, &bad, &boolean);
    jthrowable thrown = (*e)->ExceptionOccurred(e);
    if (thrown) {
        (*e)->ExceptionClear(e);
        Value h = jb_handle(thrown);
        (*e)->PopLocalFrame(e, NULL);
        cljn_throw(h);
    }
    if (bad) {
        (*e)->PopLocalFrame(e, NULL);
        jb_throw("jvm-unsupported-value", "valor nativo sem equivalente Java na ponte");
    }
    Value out = boolean >= 0 ? (boolean ? TRUEV : FALSEV) : jb_to_native(result);
    (*e)->PopLocalFrame(e, NULL);
    return out;
}

/* jvm_hooks.release: drop the global reference of a swept handle. */
static void jb_release(void *ref) {
    if (jb.env) (*jb.env)->DeleteGlobalRef(jb.env, (jobject)ref);
}

/* jvm_hooks.write: `str` (toString) or `#object[...]` text of a handle. */
static void jb_write(void *sb, void *ref, int mode) {
    JNIEnv *e = jb.env;
    (*e)->PushLocalFrame(e, 8);
    jobject text = (*e)->CallStaticObjectMethod(e, jb.invoke, jb.print_form, (jobject)ref,
                                                (jboolean)(mode != PRINT_STR));
    if ((*e)->ExceptionCheck(e) || !text) {
        (*e)->ExceptionClear(e);
        sb_str((SB *)sb, "#object[?]");
    } else {
        size_t len;
        char *bytes = jb_text((jstring)text, &len);
        sb_write((SB *)sb, bytes, len);
        free(bytes);
    }
    (*e)->PopLocalFrame(e, NULL);
}

__attribute__((constructor)) static void jb_install(void) {
    jvm_hooks.op = jb_op;
    jvm_hooks.release = jb_release;
    jvm_hooks.write = jb_write;
}
