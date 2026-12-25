//! The promoting arithmetic of the bootstrap `clojure.core`: `+'`, `-'`,
//! `*'`, `inc'` and `dec'` follow the rules of the checked operators of the
//! parent module, except that a long overflow gives the exact BigInt result
//! instead of an error (#1123).

use super::{
    arith, as_num, fold_arith, install_fn, num_val, one, Arith, Interp, Num, ADD, MUL, SUB,
};

/// Installs `+'`, `-'`, `*'`, `inc'` and `dec'`, which promote a long
/// overflow to a BigInt (#1123).
pub(super) fn install(it: &mut Interp) {
    install_fn(it, "+'", |a| {
        fold_arith(a, Num::I(0), |x, y| promoting(&ADD, x, y))
    });
    install_fn(it, "*'", |a| {
        fold_arith(a, Num::I(1), |x, y| promoting(&MUL, x, y))
    });
    install_fn(it, "-'", |a| match a {
        [] => Err("-' requer ao menos 1 argumento".into()),
        [only] => Ok(num_val(promoting(&SUB, Num::I(0), as_num(only)?)?)),
        [first, rest @ ..] => {
            let mut acc = as_num(first)?;
            for v in rest {
                acc = promoting(&SUB, acc, as_num(v)?)?;
            }
            Ok(num_val(acc))
        }
    });
    install_fn(it, "inc'", |a| {
        Ok(num_val(promoting(&ADD, as_num(one(a)?)?, Num::I(1))?))
    });
    install_fn(it, "dec'", |a| {
        Ok(num_val(promoting(&SUB, as_num(one(a)?)?, Num::I(1))?))
    });
}

/// Applies `op` like [`arith`], except that two longs whose result overflows
/// give the exact BigInt result.
///
/// # Errors
///
/// Fails when a BigInt result passes the 128-bit range.
fn promoting(op: &Arith, a: Num, b: Num) -> Result<Num, String> {
    match (a, b) {
        (Num::I(x), Num::I(y)) if (op.long)(x, y).is_none() => {
            arith(op, Num::B(i128::from(x)), Num::B(i128::from(y)))
        }
        _ => arith(op, a, b),
    }
}
