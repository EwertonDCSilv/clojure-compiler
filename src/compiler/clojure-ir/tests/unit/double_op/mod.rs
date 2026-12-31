//! Unit tests of the unboxed-double operation names and the runtime operator codes.

use super::{DoubleCmp, DoubleOp, NumberOperator};

const OPERATORS: [NumberOperator; 11] = [
    NumberOperator::Add,
    NumberOperator::Sub,
    NumberOperator::Mul,
    NumberOperator::Div,
    NumberOperator::Inc,
    NumberOperator::Dec,
    NumberOperator::LessThan,
    NumberOperator::LessThanOrEqual,
    NumberOperator::GreaterThan,
    NumberOperator::GreaterThanOrEqual,
    NumberOperator::Double,
];

/// Returns the operator strings of `number_operators` in the runtime source, in order.
fn runtime_operators() -> Vec<String> {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../clojure-codegen/runtime/80_core_operations.c"
    );
    let source = std::fs::read_to_string(path).expect("runtime source");
    let start = source
        .find("number_operators[] = {")
        .expect("number_operators table");
    let table = &source[start..];
    let body = &table[table.find('{').unwrap() + 1..table.find('}').unwrap()];
    body.split(',')
        .map(|item| item.trim().trim_matches('"').to_owned())
        .filter(|item| !item.is_empty())
        .collect()
}

#[test]
fn every_operator_code_indexes_its_symbol_in_the_runtime_table() {
    let table = runtime_operators();
    assert_eq!(table.len(), OPERATORS.len());
    for operator in OPERATORS {
        let code = usize::try_from(operator.abi_code()).unwrap();
        assert_eq!(table[code], operator.symbol(), "{operator:?}");
    }
}

#[test]
fn arithmetic_and_comparison_mnemonics_are_distinct_f_prefixed_names() {
    let names = [
        DoubleOp::Add.mnemonic(),
        DoubleOp::Sub.mnemonic(),
        DoubleOp::Mul.mnemonic(),
        DoubleOp::Div.mnemonic(),
        DoubleCmp::LessThan.mnemonic(),
        DoubleCmp::LessThanOrEqual.mnemonic(),
        DoubleCmp::GreaterThan.mnemonic(),
        DoubleCmp::GreaterThanOrEqual.mnemonic(),
    ];
    assert_eq!(
        names,
        ["fadd", "fsub", "fmul", "fdiv", "flt", "fle", "fgt", "fge"]
    );
}
