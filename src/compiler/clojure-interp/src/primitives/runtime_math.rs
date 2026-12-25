//! The runtime's `java.lang.Math` primitive, `(__cljn-math op x y)`
//! (`runtime/82_math.c`), which the compiled core's `Math` statics call
//! (#1235).
//!
//! Operation codes are the runtime's `MATH_*` numbers, which the compiled
//! core's `math-op` callers pass. Each applies to the double values of `x`
//! and `y` with Java's results for NaN, the infinities and -0.0; unary
//! operations ignore `y`. `Math/random` draws from a splitmix64 sequence the
//! clock seeds, as the runtime's does: not cryptographic and not the JVM's
//! sequence.

use super::install_fn;
use super::numbers::{as_num, to_f};
use crate::Interp;
use clojure_value::Value;
use std::cell::Cell;

/// `Math.pow`.
const MATH_POW: i64 = 0;
/// `Math.getExponent`, an integer result.
const MATH_GET_EXPONENT: i64 = 10;
/// `Math.round`, a Long result.
const MATH_ROUND: i64 = 14;
/// `Math.random`, which takes no operand.
const MATH_RANDOM: i64 = 15;
/// `Math.scalb`, `Math.max` and `Math.min`, the other binary operations.
const BINARY: [i64; 4] = [MATH_POW, 9, 12, 13];

/// The `splitmix64` increment.
const GOLDEN_GAMMA: u64 = 0x9e37_79b9_7f4a_7c15;

thread_local! {
    /// INVARIANT: the state of `Math/random`'s generator; 0 until the first
    /// call seeds it, as the runtime's `math_random_state`.
    static RANDOM_STATE: Cell<u64> = const { Cell::new(0) };
}

/// Installs `__cljn-math`.
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "__cljn-math", math);
}

/// `(__cljn-math op x y)`: a double, an integer for `getExponent`, a Long for
/// `round`; a non-numeric operand fails with the runtime's message.
fn math(args: &[Value]) -> Result<Value, String> {
    let Some(Value::Int(op)) = args.first() else {
        return Err("Math: código de operação não-inteiro".to_string());
    };
    let operand = |at: usize| -> Result<f64, String> {
        let value = args.get(at).unwrap_or(&Value::Nil);
        as_num(value)
            .map(to_f)
            .map_err(|_| "Math: esperava número".to_string())
    };
    let x = if *op == MATH_RANDOM { 0.0 } else { operand(1)? };
    let y = if BINARY.contains(op) {
        operand(2)?
    } else {
        0.0
    };
    Ok(match *op {
        MATH_GET_EXPONENT => Value::Int(get_exponent(x)),
        MATH_ROUND => Value::Int(round(x)),
        code => Value::Float(double_op(code, x, y)),
    })
}

/// The double result of operation `op`, or NaN for an unknown code.
fn double_op(op: i64, x: f64, y: f64) -> f64 {
    match op {
        MATH_POW => x.powf(y),
        1 => x.ln(),
        2 => x.exp(),
        3 => x.sqrt(),
        4 => x.floor(),
        5 => x.ceil(),
        6 => x.round_ties_even(),
        7 => x.abs(),
        8 => x.log10(),
        9 => scalb(x, y),
        11 => signum(x),
        12 => java_max(x, y),
        13 => java_min(x, y),
        MATH_RANDOM => random(),
        _ => f64::NAN,
    }
}

/// `Math.max(double, double)`: NaN when either is NaN, and 0.0 above -0.0.
fn java_max(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { b } else { a };
    }
    if a >= b {
        a
    } else {
        b
    }
}

/// `Math.min(double, double)`: NaN when either is NaN, and -0.0 below 0.0.
fn java_min(a: f64, b: f64) -> f64 {
    if a.is_nan() || b.is_nan() {
        return f64::NAN;
    }
    if a == 0.0 && b == 0.0 {
        return if a.is_sign_negative() { a } else { b };
    }
    if a <= b {
        a
    } else {
        b
    }
}

/// `Math.signum(double)`: NaN and ±0.0 unchanged, otherwise ±1.0.
fn signum(x: f64) -> f64 {
    if x.is_nan() || x == 0.0 {
        x
    } else {
        x.signum()
    }
}

/// `Math.getExponent(double)`: the unbiased exponent of `x`; 1024 for NaN
/// and the infinities, -1023 for zero and subnormals.
fn get_exponent(x: f64) -> i64 {
    i64::try_from((x.to_bits() >> 52) & 0x7ff).unwrap_or(0) - 1023
}

/// `Math.round(double)`: the long nearest `x`, ties toward positive
/// infinity; 0 for NaN, and the Long bounds beyond them (Rust's saturating
/// float-to-integer cast).
fn round(x: f64) -> i64 {
    if x.is_nan() {
        return 0;
    }
    let floor = x.floor();
    let nearest = if x - floor >= 0.5 { floor + 1.0 } else { floor };
    nearest as i64
}

/// The largest power-of-two step [`scalb`] multiplies by at once.
const SCALB_STEP: i32 = 1000;

/// `Math.scalb(double, int)`: `x`·2^`n`, with `n` clamped to ±4096 first,
/// applied in steps of 2^±1000 that stay normal; unlike the runtime's
/// `scalbn`, a subnormal result may round twice.
fn scalb(x: f64, n: f64) -> f64 {
    let mut exponent = n.clamp(-4096.0, 4096.0) as i32;
    let mut result = x;
    while exponent.abs() > SCALB_STEP {
        let step = SCALB_STEP * exponent.signum();
        result *= 2f64.powi(step);
        exponent -= step;
    }
    result * 2f64.powi(exponent)
}

/// `Math.random()`: a double in [0.0, 1.0).
fn random() -> f64 {
    RANDOM_STATE.with(|state| {
        if state.get() == 0 {
            state.set(seed());
        }
        let next = state.get().wrapping_add(GOLDEN_GAMMA);
        state.set(next);
        let mut z = next;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        z ^= z >> 31;
        (z >> 11) as f64 * f64::powi(2.0, -53)
    })
}

/// The generator's seed: the clock and the process id.
fn seed() -> u64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.as_secs());
    (now << 20) ^ u64::from(std::process::id()) ^ GOLDEN_GAMMA
}

#[cfg(test)]
#[path = "../../tests/unit/runtime_math/mod.rs"]
mod tests;
