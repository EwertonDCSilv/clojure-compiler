//! The text of doubles in the bootstrap interpreter (#619).
//!
//! Clojure prints a double with `java.lang.Double.toString`, and so does
//! the native runtime (`runtime/89_double_text.c`): the shortest
//! round-tripping digits, at least two, plain in `[1e-3, 1e7)` and
//! `d.dddE±n` outside. The digits come from
//! [`clojure_syntax::java_double_text`], which the reader also uses. NaN and
//! the infinities print as `##NaN`, `##Inf` and `##-Inf`, while `str` of one
//! gives `Double.toString`'s `NaN`, `Infinity` and `-Infinity`.

use clojure_syntax::java_double_text;

/// Appends the printed form of `x`, as `pr` and `print` write it.
pub(crate) fn write_double(out: &mut String, x: f64) {
    if x.is_nan() {
        out.push_str("##NaN");
    } else if x.is_infinite() {
        out.push_str(if x > 0.0 { "##Inf" } else { "##-Inf" });
    } else {
        out.push_str(&java_double_text(x));
    }
}

/// The `str` text of `x`: `Double.toString`, which names NaN and the
/// infinities in words, unlike the printed form.
pub fn double_str_text(x: f64) -> String {
    if x.is_nan() {
        "NaN".to_owned()
    } else if x.is_infinite() {
        (if x > 0.0 { "Infinity" } else { "-Infinity" }).to_owned()
    } else {
        java_double_text(x)
    }
}

#[cfg(test)]
#[path = "../tests/unit/number_text/mod.rs"]
mod tests;
