/*
 * The `Double.toString` text of doubles (#619).
 *
 * Clojure prints a double with java.lang.Double.toString (JDK 19+): the
 * shortest decimal of at least two digits that reads back as the same double;
 * among the decimals of that length, the one closest to the value, with an
 * exact tie going to the even digit; plain notation for magnitudes in
 * [1e-3, 1e7) and computerized scientific notation (`d.dddE±n`) otherwise,
 * always with a fraction digit. This fragment computes that text for `print`,
 * `str` and the writers of 90_print.c. It mirrors
 * clojure-syntax/src/double_text.rs, which the reader and the bootstrap
 * interpreter use, so both engines print the same digits.
 *
 * The digits come from the C library's correctly rounded `%.*e`, which rounds
 * the exact binary value half to even, at the smallest precision that some
 * decimal reads back at through strtod, found by binary search over 2..17
 * digits; 17 digits always read back. Next to a power of two the nearest
 * decimal can miss the narrower half of the rounding interval, and the
 * decimal above it is taken, as the JDK does.
 *
 * Ownership: pure functions over caller buffers; nothing here allocates,
 * roots or throws.
 */

/* Buffer size of a double's text: sign, 17 digits, point, `E-324` and NUL. */
#define DOUBLE_TEXT_MAX 32

/* Fewest and most significant digits `Double.toString` prints. */
enum { DOUBLE_MIN_DIGITS = 2, DOUBLE_MAX_DIGITS = 17 };

/* Magnitudes 10^DOUBLE_PLAIN_MIN_EXP <= |x| < 10^DOUBLE_PLAIN_END_EXP print
 * without an exponent. */
enum { DOUBLE_PLAIN_MIN_EXP = -3, DOUBLE_PLAIN_END_EXP = 7 };

/* The significant digits of a non-negative finite double, without trailing
 * zeros ("0" for zero), and the power of ten of the first one. */
typedef struct {
    char digits[DOUBLE_MAX_DIGITS + 1];
    int exponent;
} DoubleDigits;

/* Reads `%.*e` text `text` ("d.ddde±n", whatever the radix character) into
 * `out`. Pure; does not allocate. */
static void double_parse_exponential(const char *text, DoubleDigits *out) {
    size_t n = 0;
    const char *p = text;
    for (; *p != '\0' && *p != 'e' && *p != 'E'; p++) {
        if (*p >= '0' && *p <= '9' && n < DOUBLE_MAX_DIGITS) {
            out->digits[n++] = *p;
        }
    }
    while (n > 1 && out->digits[n - 1] == '0') {
        n--;
    }
    out->digits[n] = '\0';
    out->exponent = *p != '\0' ? (int)strtol(p + 1, NULL, 10) : 0;
}

/* Whether `%.*e` text `text` reads back as `x`. Pure. */
static int double_reads_back(const char *text, double x) {
    return strtod(text, NULL) == x;
}

/* Replaces `%.*e` text `text` of a positive double with the decimal one unit
 * above it in its last digit, carrying left over the radix character;
 * `9.99e5` becomes `1.00e6`. `text` has room for the one longer exponent.
 * Pure. */
static void double_next_up(char text[DOUBLE_TEXT_MAX]) {
    char *e = strpbrk(text, "eE");
    if (e == NULL) {
        return;
    }
    for (char *p = e - 1; p >= text; p--) {
        if (*p < '0' || *p > '9') {
            continue;
        }
        if (*p != '9') {
            (*p)++;
            return;
        }
        *p = '0';
    }
    /* Every digit carried: the mantissa is 1.00…0 at the next power of ten. */
    text[0] = '1';
    int exponent = (int)strtol(e + 1, NULL, 10) + 1;
    snprintf(e + 1, (size_t)(DOUBLE_TEXT_MAX - (e + 1 - text)), "%d", exponent);
}

/* Whether some `digits`-digit decimal reads back as positive finite `x`,
 * leaving in `text` the one `Double.toString` takes at that length: the
 * correctly rounded decimal, or else the one above it. Only next to a power
 * of two, where the rounding interval is narrower below the value, can the
 * nearest decimal miss while the one above reads back; the one below is then
 * farther away on the narrow side. Pure; does not allocate. */
static int double_fits(double x, int digits, char text[DOUBLE_TEXT_MAX]) {
    int n = snprintf(text, DOUBLE_TEXT_MAX, "%.*e", digits - 1, x);
    if (n < 0 || n >= DOUBLE_TEXT_MAX - 1) {
        return 0;
    }
    if (double_reads_back(text, x)) {
        return 1;
    }
    double_next_up(text);
    return double_reads_back(text, x);
}

/* The digits `Double.toString` prints for positive finite `x`: those of the
 * shortest length of at least two digits that some decimal reads back at, as
 * [`double_fits`] chooses them. A decimal of `n` digits is also one of
 * `n + 1`, so fitting is monotonic in the length and a binary search finds
 * it. Pure; at most five formatting round trips. */
static void double_shortest_digits(double x, DoubleDigits *out) {
    char text[DOUBLE_TEXT_MAX];
    int lo = DOUBLE_MIN_DIGITS;
    int hi = DOUBLE_MAX_DIGITS;
    while (lo < hi) {
        int mid = lo + (hi - lo) / 2;
        if (double_fits(x, mid, text)) {
            hi = mid;
        } else {
            lo = mid + 1;
        }
    }
    double_fits(x, lo, text);
    double_parse_exponential(text, out);
}

/* Appends `count` copies of `c` to `out` at `*n`. Pure. */
static void double_put_repeated(char *out, size_t *n, char c, int count) {
    for (int i = 0; i < count; i++) {
        out[(*n)++] = c;
    }
}

/* Appends the plain layout of `d` to `out` at `*n`, for an exponent in
 * [DOUBLE_PLAIN_MIN_EXP, DOUBLE_PLAIN_END_EXP): `0.000ddd`, `ddd00.0` or
 * `dd.ddd`. Pure. */
static void double_plain_layout(const DoubleDigits *d, char *out, size_t *n) {
    size_t len = strlen(d->digits);
    if (d->exponent < 0) {
        memcpy(out + *n, "0.", 2);
        *n += 2;
        double_put_repeated(out, n, '0', -d->exponent - 1);
        memcpy(out + *n, d->digits, len);
        *n += len;
        return;
    }
    size_t integer_len = (size_t)d->exponent + 1;
    size_t head = len < integer_len ? len : integer_len;
    memcpy(out + *n, d->digits, head);
    *n += head;
    double_put_repeated(out, n, '0', (int)(integer_len - head));
    out[(*n)++] = '.';
    if (len <= integer_len) {
        out[(*n)++] = '0';
        return;
    }
    memcpy(out + *n, d->digits + integer_len, len - integer_len);
    *n += len - integer_len;
}

/* Appends the scientific layout `d.dddE±n` of `d` to `out` at `*n`, with at
 * least one fraction digit. Pure. */
static void double_scientific_layout(const DoubleDigits *d, char *out, size_t *n) {
    size_t len = strlen(d->digits);
    out[(*n)++] = d->digits[0];
    out[(*n)++] = '.';
    if (len == 1) {
        out[(*n)++] = '0';
    } else {
        memcpy(out + *n, d->digits + 1, len - 1);
        *n += len - 1;
    }
    *n += (size_t)snprintf(out + *n, DOUBLE_TEXT_MAX - *n, "E%d", d->exponent);
}

/* The text of NaN or an infinity `d`: as the JVM printer writes it
 * (`##NaN`, `##Inf`, `##-Inf`), or as `Double.toString` does when `as_text`
 * (`NaN`, `Infinity`, `-Infinity`), which `str` of the double uses; NULL for
 * a finite double. `d != d` holds only for NaN, and finite doubles never
 * exceed DBL_MAX in magnitude, so no <math.h> is needed. Pure. */
static const char *double_special_text(double d, int as_text) {
    if (d != d) {
        return as_text ? "NaN" : "##NaN";
    }
    if (d > 1.7976931348623157e308) {
        return as_text ? "Infinity" : "##Inf";
    }
    if (d < -1.7976931348623157e308) {
        return as_text ? "-Infinity" : "##-Inf";
    }
    return NULL;
}

/* Whether the sign bit of `x` is set, also for -0.0, without <math.h>, which
 * only the optional math module links. Pure. */
static int double_sign_bit(double x) {
    uint64_t bits;
    memcpy(&bits, &x, sizeof bits);
    return (int)(bits >> 63);
}

/* Writes the `Double.toString` text of finite `x` into `out`, NUL-terminated,
 * and returns its length: `1234567.0`, `0.001`, `1.0E7`, `4.9E-324`, and
 * `-0.0` for negative zero. Non-finite values are the caller's concern. Pure;
 * does not allocate. */
static size_t double_java_text(double x, char out[DOUBLE_TEXT_MAX]) {
    DoubleDigits d = {.digits = "0", .exponent = 0};
    size_t n = 0;
    if (double_sign_bit(x)) {
        out[n++] = '-';
        x = -x;
    }
    if (x != 0.0) {
        double_shortest_digits(x, &d);
    }
    if (d.exponent >= DOUBLE_PLAIN_MIN_EXP && d.exponent < DOUBLE_PLAIN_END_EXP) {
        double_plain_layout(&d, out, &n);
    } else {
        double_scientific_layout(&d, out, &n);
    }
    out[n] = '\0';
    return n;
}
