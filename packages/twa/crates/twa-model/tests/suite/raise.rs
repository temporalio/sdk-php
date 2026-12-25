use crate::checker::Model;
use crate::small::model;

const GRAPH: &str = "0: function remainder [divisor] takes s0
  b0 handler b2
    1: r0 = remainder 7, s0
    1: jump b1
  b1
    2: return r0
  b2
    3: return \"caught\"
";

const CHECKS: &str = "ANumber == state.status = \"completed\" => state.result = 1

ACaughtError == state.status = \"completed\" => state.result = \"caught\"

NoAssumption == state.assumed.error = \"\"
";

fn remainder(name: &str, divisor: &str) -> Model {
    model(name, GRAPH, divisor, CHECKS)
}

#[test]
fn a_known_operand_raises_nothing() {
    let model = remainder("raise-number", "3");

    assert_eq!(model.verdict("ANumber"), "ok");
    assert_eq!(model.verdict("NoAssumption"), "ok");
}

#[test]
fn a_known_operand_raises() {
    let model = remainder("raise-zero", "0");

    assert_eq!(model.verdict("ACaughtError"), "ok");
    assert_eq!(model.verdict("NoAssumption"), "ok");
}

#[test]
fn an_unknown_operand_is_an_assumption() {
    let model = remainder("raise-unknown", "Opaque");

    assert_eq!(model.verdict("NoAssumption"), "invariant");
}
