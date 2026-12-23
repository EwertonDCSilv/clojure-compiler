/* Runtime POSIX declarations: see 00_types.c. */
#define _DEFAULT_SOURCE
#include <stdint.h>
#include <stdio.h>
#include <string.h>

/*
 * Regex engine harness (ADR-0022, #371). A single translation unit with the
 * runtime, so it can call the regex fragments directly:
 *
 * - every case of the dialect table shared with the analyzer's recognizer
 *   (tests/regex/dialect_table.inc) compiles, or fails with the same class and
 *   message;
 * - matches agree with java.util.regex results recorded from Clojure 1.12.5
 *   on the JVM (re-find and re-matches over the same pattern and input);
 * - every prefix of every table pattern compiles or fails cleanly and runs over
 *   adversarial inputs, so ASan/UBSan (`make test-runtime-sanitize`) cover the
 *   parser and matcher on malformed and truncated input.
 */
#include "../../runtime.c"

#define CHECK(condition)                                                        \
    do {                                                                        \
        if (!(condition)) {                                                     \
            fprintf(stderr, "CHECK falhou em %s:%d: %s\n", __FILE__, __LINE__, \
                    #condition);                                                \
            return 1;                                                           \
        }                                                                       \
    } while (0)

enum { OK, DIALECT, INVALID };

typedef struct {
    int kind;
    const char *pattern;
    const char *message;
} DialectCase;

static const DialectCase DIALECT_CASES[] = {
#define RX_CASE(kind, pattern, message) {kind, pattern, message},
#include "../../../../../tests/regex/dialect_table.inc"
#undef RX_CASE
};

/* A match case: mode 'f' (re-find) or 'm' (re-matches) and the JVM result as
 * rendered by `render`. */
typedef struct {
    char mode;
    const char *pattern;
    const char *input;
    const char *expected;
} MatchCase;

static const MatchCase MATCH_CASES[] = {
    {'f', "(a*)*b", "aaab", "[aaab|]"},
    {'f', "((a)|b)*", "ab", "[ab|b|a]"},
    {'f', "x$", "x\r\n", "[x]"},
    {'f', "x$", "x\n\n", "nil"},
    {'f', "^b", "a\nb", "nil"},
    {'f', "(?m)^b", "a\nb", "[b]"},
    {'f', "\\bé", " é", "nil"},
    {'f', "a.c", "a\nc", "nil"},
    {'f', "(?s)a.c", "a\nc", "[a\nc]"},
    {'f', "(?i)ABC", "xabcx", "[abc]"},
    {'f', "(?i)é", "É", "nil"},
    {'f', "a+?", "aaa", "[a]"},
    {'f', "a{2,3}", "aaaa", "[aaa]"},
    {'f', "a{2,3}?", "aaaa", "[aa]"},
    {'f', "(a|ab)(c|bcd)(d*)", "abcd", "[abcd|a|bcd|]"},
    {'f', "\\d+", "abc 123 45", "[123]"},
    {'f', "[^a-c]+", "abcxyz", "[xyz]"},
    {'f', "\\Qa.b\\E", "aXb a.b", "[a.b]"},
    {'f', "\\Qab\\E*", "abbb", "[abbb]"},
    {'f', "\\Qab\\E*", "a", "[a]"},
    {'f', "(?x) a b # c\n c", "abc", "[abc]"},
    {'f', "(a)|(b)", "b", "[b|~|b]"},
    {'f', "x*", "", "[]"},
    {'f', "\\s\\S\\w\\W", " a_!", "[ a_!]"},
    {'f', "😀+", "x😀😀", "[😀😀]"},
    {'f', ".", "😀", "[😀]"},
    {'f', "\\x{1F600}", "😀", "[😀]"},
    {'f', "a\\Z", "a\n", "[a]"},
    {'f', "a\\z", "a\n", "nil"},
    {'f', "(?m)a$", "a\r\nb", "[a]"},
    {'f', "$", "a\r\n", "[]"},
    {'f', "\\Bb", "ab", "[b]"},
    {'f', "(?i)[a-c]+", "ABCd", "[ABC]"},
    {'f', "(?i)[^a]", "A", "nil"},
    {'f', "(a*)+", "b", "[|]"},
    {'f', "(a|b)*?c", "abc", "[abc|b]"},
    {'f', "(?:a|(b))+", "ab", "[ab|b]"},
    {'f', "(?:(a)|b)+", "ab", "[ab|a]"},
    {'f', "(?m)^$", "a\n\nb", "[]"},
    {'f', "(?m)$", "\r\n", "[]"},
    {'f', "^$", "", "[]"},
    {'f', "[]a]+", "a]]b", "[a]]]"},
    {'f', "[\\d-z]+", "1-z", "[1-z]"},
    {'f', "(?i:a)b", "AB", "nil"},
    {'f', "(?i)a(?-i)b", "AB", "nil"},
    {'f', "(?:a{2}){2}", "aaaaa", "[aaaa]"},
    {'f', "é", "café", "[é]"},
    {'f', "\\u00e9\\0101", "éA", "[éA]"},
    {'m', "a*", "aaa", "[aaa]"},
    {'m', "a", "ab", "nil"},
    {'m', "(a|ab)", "ab", "[ab|ab]"},
    {'m', "abc|ab", "ab", "[ab]"},
    {'m', "x$", "x\n", "nil"},
    {'m', "(a*)*b", "aaab", "[aaab|]"},
    {'m', "(\\d+)-(\\d+)", "12-345", "[12-345|12|345]"},
    {'m', ".*", "a\u2028", "nil"},
    {'m', "(?s).*", "a\u2028", "[a\u2028]"},
};

static Value str_value(const char *s) {
    return cljn_str_from(s, (long)strlen(s));
}

/* The expected compile result of a dialect case: "" or "<class>: <message>". */
static void expected_message(const DialectCase *c, char *buf, size_t size) {
    const char *prefix = c->kind == DIALECT ? "construção regex fora do dialeto suportado"
                                            : "padrão regex inválido";
    if (c->kind == OK) {
        buf[0] = '\0';
        return;
    }
    snprintf(buf, size, "%s: %s", prefix, c->message);
}

static int test_dialect_table_matches_the_analyzer(void) {
    char expected[256];
    for (size_t i = 0; i < sizeof DIALECT_CASES / sizeof DIALECT_CASES[0]; i++) {
        const DialectCase *c = &DIALECT_CASES[i];
        Value program = cljn_regex_compile(str_value(c->pattern));
        expected_message(c, expected, sizeof expected);
        if (c->kind == OK) {
            CHECK(obj_type(program) == T_BYTES);
            continue;
        }
        CHECK(obj_type(program) == T_STR);
        Str *s = (Str *)program;
        if ((size_t)s->len != strlen(expected) || memcmp(s->data, expected, (size_t)s->len) != 0) {
            fprintf(stderr, "padrão %s: esperava \"%s\", obteve \"%.*s\"\n", c->pattern, expected,
                    (int)s->len, s->data);
            return 1;
        }
    }
    return 0;
}

/* Renders an engine result like the generator of MATCH_CASES: nil, or the
 * groups g0|g1|... in brackets with ~ for an unset group. */
static void render(Value result, char *buf, size_t size) {
    if (result == NIL) {
        snprintf(buf, size, "nil");
        return;
    }
    size_t used = (size_t)snprintf(buf, size, "[");
    int64_t count = cljn_vec_count_raw(result);
    for (int64_t i = 2; i < count && used < size; i++) {
        Value g = cljn_nth(result, MK_FIX(i));
        const char *sep = i > 2 ? "|" : "";
        int n = g == NIL ? snprintf(buf + used, size - used, "%s~", sep)
                         : snprintf(buf + used, size - used, "%s%.*s", sep,
                                    (int)((Str *)g)->len, ((Str *)g)->data);
        used += (size_t)n;
    }
    if (used < size) {
        snprintf(buf + used, size - used, "]");
    }
}

static int test_matches_agree_with_the_jvm(void) {
    char got[256];
    for (size_t i = 0; i < sizeof MATCH_CASES / sizeof MATCH_CASES[0]; i++) {
        const MatchCase *c = &MATCH_CASES[i];
        Value program = cljn_regex_compile(str_value(c->pattern));
        CHECK(obj_type(program) == T_BYTES);
        cljn_gc_push(program);
        Value input = str_value(c->input);
        Value result = c->mode == 'f' ? cljn_regex_find(program, input, MK_FIX(0))
                                      : cljn_regex_matches(program, input);
        cljn_gc_popn(1);
        render(result, got, sizeof got);
        if (strcmp(got, c->expected) != 0) {
            fprintf(stderr, "%c %s: esperava %s, obteve %s\n", c->mode, c->pattern, c->expected,
                    got);
            return 1;
        }
    }
    return 0;
}

static int test_find_starts_at_the_given_offset_and_reports_the_end(void) {
    Value program = cljn_regex_compile(str_value("\\d+"));
    cljn_gc_push(program);
    Value result = cljn_regex_find(program, str_value("a12b345"), MK_FIX(3));
    CHECK(result != NIL);
    CHECK(cljn_nth(result, MK_FIX(0)) == MK_FIX(4));
    CHECK(cljn_nth(result, MK_FIX(1)) == MK_FIX(7));
    CHECK(cljn_regex_find(program, str_value("a12"), MK_FIX(4)) == NIL);
    cljn_gc_popn(1);
    return 0;
}

static int str_equals(Value v, const char *expected) {
    size_t n = strlen(expected);
    /* An empty string may have NULL data, which memcmp must not receive. */
    return obj_type(v) == T_STR && (size_t)((Str *)v)->len == n &&
           (n == 0 || memcmp(((Str *)v)->data, expected, n) == 0);
}

static int test_cursors_slice_and_step_by_code_point(void) {
    Value s = str_value("a\xc3\xa9\xf0\x9f\x98\x80z"); /* a, é, U+1F600, z */
    cljn_gc_push(s);
    CHECK(cljn_regex_next(s, MK_FIX(0)) == MK_FIX(1));
    CHECK(cljn_regex_next(s, MK_FIX(1)) == MK_FIX(3));
    CHECK(cljn_regex_next(s, MK_FIX(3)) == MK_FIX(7));
    CHECK(cljn_regex_next(s, MK_FIX(8)) == NIL);
    CHECK(str_equals(cljn_regex_slice(s, MK_FIX(1), MK_FIX(7)), "\xc3\xa9\xf0\x9f\x98\x80"));
    CHECK(str_equals(cljn_regex_slice(s, MK_FIX(7), NIL), "z"));
    CHECK(str_equals(cljn_regex_slice(s, MK_FIX(8), NIL), ""));
    cljn_gc_popn(1);
    return 0;
}

static const char *const ADVERSARIAL_INPUTS[] = {
    "", "a", "aaaaaaaaaaaaaaaaaaaaaaaaaaaaab", "\r\n", "\n\n", "é😀\xc3", "]]((\\",
    "x\xff\xfe", "abcabcabc", "a\nb\r\nc ",
};

/* Compiles every prefix of every table pattern and runs each program found
 * over adversarial inputs; the result is ignored, only memory safety and
 * termination are checked. */
static int test_prefixes_compile_or_fail_cleanly(void) {
    size_t ninputs = sizeof ADVERSARIAL_INPUTS / sizeof ADVERSARIAL_INPUTS[0];
    for (size_t i = 0; i < sizeof DIALECT_CASES / sizeof DIALECT_CASES[0]; i++) {
        const char *pattern = DIALECT_CASES[i].pattern;
        for (size_t len = 0; len <= strlen(pattern); len++) {
            Value program = cljn_regex_compile(cljn_str_from(pattern, (long)len));
            CHECK(obj_type(program) == T_BYTES || obj_type(program) == T_STR);
            if (obj_type(program) != T_BYTES) {
                continue;
            }
            cljn_gc_push(program);
            for (size_t k = 0; k < ninputs; k++) {
                (void)cljn_regex_find(program, str_value(ADVERSARIAL_INPUTS[k]), MK_FIX(0));
                (void)cljn_regex_matches(program, str_value(ADVERSARIAL_INPUTS[k]));
            }
            cljn_gc_popn(1);
        }
    }
    return 0;
}

static int test_limits_are_errors(void) {
    size_t big = RX_MAX_SOURCE + 1;
    char *source = malloc(big);
    CHECK(source != NULL);
    memset(source, 'a', big);
    Value too_long = cljn_regex_compile(cljn_str_from(source, (long)big));
    free(source);
    CHECK(obj_type(too_long) == T_STR);
    Value too_large = cljn_regex_compile(str_value("(?:(?:a{1000}){1000}){1000}"));
    CHECK(obj_type(too_large) == T_STR);
    return 0;
}

int main(void) {
    CHECK(test_dialect_table_matches_the_analyzer() == 0);
    CHECK(test_matches_agree_with_the_jvm() == 0);
    CHECK(test_find_starts_at_the_given_offset_and_reports_the_end() == 0);
    CHECK(test_cursors_slice_and_step_by_code_point() == 0);
    CHECK(test_prefixes_compile_or_fail_cleanly() == 0);
    CHECK(test_limits_are_errors() == 0);
    printf("runtime C regex tests: ok\n");
    return 0;
}
