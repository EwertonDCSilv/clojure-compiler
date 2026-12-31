//! Unit tests of the inline primitive table [`InlineOp`] (#1456): the slow
//! symbols, arities, mnemonics, and the power-of-two division choice.

use super::InlineOp;

#[test]
fn each_operation_names_the_slow_symbol_of_its_catalog_row() {
    let symbols = [
        (
            InlineOp::UncheckedInc,
            "cljn_unchecked_inc",
            1,
            "unchecked-inc",
        ),
        (InlineOp::Quot, "cljn_quot", 2, "quot"),
        (InlineOp::Mod, "cljn_mod", 2, "mod"),
        (
            InlineOp::QuotByPowerOfTwo(8),
            "cljn_quot",
            2,
            "quot.pow2(8)",
        ),
        (InlineOp::ModByPowerOfTwo(4), "cljn_mod", 2, "mod.pow2(4)"),
        (InlineOp::Max, "cljn_max2", 2, "max"),
        (InlineOp::Min, "cljn_min2", 2, "min"),
        (InlineOp::Count, "cljn_count", 1, "count"),
        (InlineOp::Nth, "cljn_nth", 2, "nth"),
        (InlineOp::IsZero, "cljn_zerop", 1, "zero?"),
    ];
    for (op, symbol, arity, mnemonic) in symbols {
        assert_eq!(op.slow_symbol(), symbol);
        assert_eq!(op.arity(), arity);
        assert_eq!(op.mnemonic(), mnemonic);
    }
}

#[test]
fn only_a_positive_power_of_two_literal_selects_the_shift() {
    assert_eq!(
        InlineOp::division(true, Some(8)),
        InlineOp::QuotByPowerOfTwo(8)
    );
    assert_eq!(
        InlineOp::division(false, Some(1)),
        InlineOp::ModByPowerOfTwo(1)
    );
    assert_eq!(InlineOp::division(true, Some(6)), InlineOp::Quot);
    assert_eq!(InlineOp::division(false, Some(-4)), InlineOp::Mod);
    assert_eq!(InlineOp::division(false, Some(0)), InlineOp::Mod);
    assert_eq!(InlineOp::division(true, None), InlineOp::Quot);
}
