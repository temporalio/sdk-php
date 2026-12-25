use crate::checker::Size;
use crate::small::model;

const GRAPH: &str = include_str!("../graphs/sizes.txt");
const CHECKS: &str = r#"Answers == {<<"small", "size", 8>>, <<"big", "size", 13>>, <<"big", "size", 18>>}

ResultIsAnAnswer == state.status = "completed" => state.result \in Answers

ResultIsNotSmall == state.result /= <<"small", "size", 8>>

ResultIsNotBig == state.result /= <<"big", "size", 18>>
"#;

#[test]
fn size_of_a_program_in_a_different_language() {
    assert_eq!(model("sizes", GRAPH, "<<1, 2>>", CHECKS).size(), Size { distinct: 8, generated: 16, depth: 4 });
}

#[test]
fn verdicts_of_a_program_in_a_different_language() {
    let model = model("sizes-verdicts", GRAPH, "<<1, 2>>", CHECKS);

    assert_eq!(model.verdict("ResultIsAnAnswer"), "ok");
    assert_eq!(model.verdict("ResultIsNotSmall"), "invariant");
    assert_eq!(model.verdict("ResultIsNotBig"), "invariant");
    assert_eq!(model.verdict("StandardCanFinish"), "invariant");
    assert_eq!(model.verdict("StandardFinishes"), "ok");
}
