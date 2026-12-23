/*
 * Unit tests of the JVM bridge fragment (ADR-0024, #459).
 *
 * One translation unit: the runtime, the prelude the CLI generates, and
 * jvm_bridge.c, so the static helpers are testable without widening the ABI.
 * Built only by scripts/test-jvm-bridge.sh, which needs the JDK's JNI headers;
 * these tests never start a JVM.
 */
/* Runtime POSIX declarations: see 00_types.c. */
#define _DEFAULT_SOURCE
#include <stdint.h>
#include <stdio.h>

#include "../../runtime.c"

static const unsigned char cljn_bridge_class[] = {0};
static const int cljn_bridge_class_len = 1;
static const char cljn_jvm_classpath[] = "";

#include "../../jvm_bridge/jvm_bridge.c"

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

/* Round-trips `text` through UTF-16 and back; returns its unit count. */
static size_t round_trip(const char *text, char *back, size_t *back_len) {
    uint16_t units[64];
    size_t n = jb_utf16_from_wtf8((const unsigned char *)text, strlen(text), units);
    *back_len = jb_wtf8_from_utf16(units, n, back);
    return n;
}

static int test_utf16_conversions(void) {
    char back[192];
    size_t len = 0;
    CHECK(round_trip("abc", back, &len) == 3 && len == 3 && memcmp(back, "abc", 3) == 0);
    /* U+00E9 is one unit; U+1F600 becomes a surrogate pair. */
    CHECK(round_trip("\xC3\xA9", back, &len) == 1 && len == 2);
    const char *emoji = "\xF0\x9F\x98\x80";
    CHECK(round_trip(emoji, back, &len) == 2 && len == 4 && memcmp(back, emoji, 4) == 0);
    /* A lone surrogate (WTF-8) passes through unchanged. */
    const char *lone = "\xED\xA0\x80";
    CHECK(round_trip(lone, back, &len) == 1 && len == 3 && memcmp(back, lone, 3) == 0);
    /* A truncated final sequence becomes U+FFFD. */
    uint16_t units[4];
    CHECK(jb_utf16_from_wtf8((const unsigned char *)"a\xE2\x82", 3, units) == 2);
    CHECK(units[0] == 'a' && units[1] == 0xFFFD);
    return 0;
}

static int test_hooks_installed_before_main(void) {
    CHECK(jvm_hooks.op == jb_op);
    CHECK(jvm_hooks.release == jb_release);
    CHECK(jvm_hooks.write == jb_write);
    CHECK(jvm_hooks.class_name == jb_class_name);
    CHECK(jvm_hooks.collection == jb_collection);
    CHECK(jvm_hooks.items == jb_items);
    CHECK(jvm_hooks.relate == jb_relate);
    return 0;
}

/* #594: :native-type names the value without a Java counterpart, and only the
 * first unsupported operand is recorded. */
static int test_unsupported_operands_are_named(void) {
    Value frame = cljn_gc_enter(1);
    gc_disabled++; /* Unrooted values below live in a no-GC region. */
    CHECK(strcmp(jb_native_type(cljn_vec_empty()), "vector") == 0);
    CHECK(strcmp(jb_native_type(cljn_kw("a", 1)), "keyword") == 0);
    CHECK(strcmp(jb_native_type(cljn_map_alloc(0)), "map") == 0);
    CHECK(strcmp(jb_native_type(EMPTY), "list") == 0);
    CHECK(strcmp(jb_native_type(MK_CHAR(0x1F600)), "char") == 0);
    JbBad bad = {0, 0, NULL};
    jb_mark_bad(&bad, 1, cljn_kw("a", 1));
    jb_mark_bad(&bad, JB_RECEIVER, cljn_vec_empty());
    CHECK(bad.found && bad.index == 1 && strcmp(bad.native_type, "keyword") == 0);
    gc_disabled--;
    cljn_gc_leave(frame);
    return 0;
}

int main(void) {
    CHECK(test_utf16_conversions() == 0);
    CHECK(test_hooks_installed_before_main() == 0);
    CHECK(test_unsupported_operands_are_named() == 0);
    puts("JVM bridge C unit: ok");
    return 0;
}
