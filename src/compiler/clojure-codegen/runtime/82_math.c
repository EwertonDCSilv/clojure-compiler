/*
 * java.lang.Math statics over doubles (ADR-0028 decision 8, #996).
 *
 * `(__cljn-math op x y)` applies one libm operation to the double values of
 * numbers `x` and `y`, with Java's results for NaN, the infinities and -0.0.
 * The compiled core names each `Math` static after its operation code and
 * handles the long overloads of `abs`, `max` and `min` itself. `cljn_math` is
 * the runtime's only libm client: the default Linux link adds `-lm` only when
 * the program keeps this function, and other builds always add it. Operation
 * MATH_NANO_TIME and MATH_CURRENT_TIME_MILLIS also read the calendar clock for
 * `System/nanoTime` (#999) and `System/currentTimeMillis` (#606).
 */
#include <math.h>
#include <time.h>

/* Operation codes of `cljn_math`; the compiled core's `math-op` callers pass
 * the same numbers. ABI: keep in sync with core_compiled.clj. */
enum {
    MATH_POW = 0, MATH_LOG = 1, MATH_EXP = 2, MATH_SQRT = 3, MATH_FLOOR = 4,
    MATH_CEIL = 5, MATH_RINT = 6, MATH_ABS = 7, MATH_LOG10 = 8, MATH_SCALB = 9,
    MATH_GET_EXPONENT = 10, MATH_SIGNUM = 11, MATH_MAX = 12, MATH_MIN = 13,
    MATH_ROUND = 14, MATH_RANDOM = 15, MATH_NANO_TIME = 16,
    MATH_CURRENT_TIME_MILLIS = 17
};

/* `Math.max(double, double)`: NaN when either is NaN, and 0.0 above -0.0. Pure. */
static double java_max(double a, double b) {
    if (a != a) return a;
    if (b != b) return b;
    if (a == 0.0 && b == 0.0) return signbit(a) ? b : a;
    return a >= b ? a : b;
}

/* `Math.min(double, double)`: NaN when either is NaN, and -0.0 below 0.0. Pure. */
static double java_min(double a, double b) {
    if (a != a) return a;
    if (b != b) return b;
    if (a == 0.0 && b == 0.0) return signbit(a) ? a : b;
    return a <= b ? a : b;
}

/* `Math.signum(double)`: NaN and ±0.0 unchanged, otherwise ±1.0. Pure. */
static double java_signum(double x) {
    if (x != x || x == 0.0) return x;
    return x > 0.0 ? 1.0 : -1.0;
}

/* `Math.getExponent(double)`: the unbiased exponent of `x`; 1024 for NaN and
 * the infinities, -1023 for zero and subnormals. Pure. */
static int64_t java_get_exponent(double x) {
    uint64_t bits;
    memcpy(&bits, &x, sizeof bits);
    return (int64_t)((bits >> 52) & 0x7ff) - 1023;
}

/* `Math.round(double)`: the long nearest `x`, ties toward positive infinity;
 * 0 for NaN, and the Long bounds for values beyond them. Pure. */
static int64_t java_round(double x) {
    if (x != x) return 0;
    double r = floor(x);
    if (x - r >= 0.5) r += 1.0;
    if (r >= 9223372036854775807.0) return INT64_MAX;
    if (r <= -9223372036854775808.0) return INT64_MIN;
    return (int64_t)r;
}

/* INVARIANT: the state of `Math/random`'s generator; 0 until the first call
 * seeds it. The runtime is single-threaded (ADR-0023). */
static uint64_t math_random_state;

/* `Math.random()`: a double in [0.0, 1.0) from a splitmix64 sequence seeded
 * by the clock and process id on first use. Not cryptographic and not the
 * JVM's sequence. */
static double java_random(void) {
    if (math_random_state == 0) {
        math_random_state = ((uint64_t)time(NULL) << 20) ^ (uint64_t)getpid() ^ 0x9e3779b97f4a7c15u;
    }
    uint64_t z = (math_random_state += 0x9e3779b97f4a7c15u);
    z = (z ^ (z >> 30)) * 0xbf58476d1ce4e5b9u;
    z = (z ^ (z >> 27)) * 0x94d049bb133111ebu;
    z ^= z >> 31;
    return (double)(z >> 11) * 0x1.0p-53;
}

/* `System.nanoTime()`: nanoseconds of the C11 calendar clock, meaningful only
 * as the difference of two readings, as on the JVM. The runtime builds as
 * strict C11, which hides the monotonic clock_gettime, so a clock step shifts a
 * measured interval. A clock that cannot be read is fatal. Allocates nothing. */
static int64_t java_nano_time(void) {
    struct timespec now;
    if (timespec_get(&now, TIME_UTC) != TIME_UTC) {
        die("System/nanoTime: relógio indisponível");
    }
    return (int64_t)now.tv_sec * 1000000000 + (int64_t)now.tv_nsec;
}

/* `Math.scalb(double, int)`: `x`·2^`n`, rounded once. Pure. */
static double java_scalb(double x, double n) {
    int exponent = n > 4096.0 ? 4096 : n < -4096.0 ? -4096 : (int)n;
    return scalbn(x, exponent);
}

/* The double result of binary operation `op`, or NaN for an unknown code. */
static double math_double(intptr_t op, double x, double y) {
    switch (op) {
    case MATH_POW: return pow(x, y);
    case MATH_LOG: return log(x);
    case MATH_EXP: return exp(x);
    case MATH_SQRT: return sqrt(x);
    case MATH_FLOOR: return floor(x);
    case MATH_CEIL: return ceil(x);
    case MATH_RINT: return rint(x);
    case MATH_ABS: return fabs(x);
    case MATH_LOG10: return log10(x);
    case MATH_SCALB: return java_scalb(x, y);
    case MATH_SIGNUM: return java_signum(x);
    case MATH_MAX: return java_max(x, y);
    case MATH_MIN: return java_min(x, y);
    case MATH_RANDOM: return java_random();
    default: return NAN;
    }
}

/*
 * `(__cljn-math op x y)`: `Math` operation number `op` (MATH_*) of the double
 * values of numbers `x` and `y`; unary operations ignore `y`, and MATH_RANDOM
 * and the clocks both operands. Returns a double, or an integer for
 * MATH_GET_EXPONENT and a Long for MATH_ROUND, MATH_NANO_TIME
 * (`System/nanoTime`, #999) and MATH_CURRENT_TIME_MILLIS
 * (`System/currentTimeMillis`, the milliseconds since the Unix epoch, #606). A non-numeric
 * operand is fatal; the compiled core checks operands first. GC: allocates the
 * result once, after reading the operands. O(1).
 * ABI: counterpart `math` in clojure-codegen/src/runtime_abi.rs.
 */
Value cljn_math(Value op, Value x, Value y) {
    if (!IS_FIX(op)) die("Math: código de operação não-inteiro");
    intptr_t code = FIX(op);
    if (code == MATH_NANO_TIME) return num_long(java_nano_time());
    if (code == MATH_CURRENT_TIME_MILLIS) return num_long(java_nano_time() / 1000000);
    double a = code == MATH_RANDOM ? 0.0 : num_to_double(x, "Math");
    double b = code == MATH_SCALB || code == MATH_POW || code == MATH_MAX || code == MATH_MIN
                   ? num_to_double(y, "Math")
                   : 0.0;
    if (code == MATH_GET_EXPONENT) return MK_FIX(java_get_exponent(a));
    if (code == MATH_ROUND) return num_long(java_round(a));
    return mk_float(math_double(code, a, b));
}
