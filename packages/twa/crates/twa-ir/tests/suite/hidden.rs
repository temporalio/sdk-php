use crate::depends::clock_is_in_result;
use crate::names::returned;
use crate::program::{Body, Program, text};
use crate::rows;
use std::rc::Rc;
use twa_ir::graph::{Constant, Creation, End, Instruction, Nothing, Operand, Row};
use twa_ir::value::Content;

fn run(row: Rc<Row>, others: impl Fn(&mut Body<Nothing>) -> Vec<Operand>) -> Body<Nothing> {
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![] }));
    let operands: Vec<_> = [object].into_iter().chain(others(&mut run)).collect();
    let result = run.compute(row, &operands);
    run.give(result);

    run
}

fn method(give: impl Fn(&mut Body<Nothing>) -> Operand) -> Body<Nothing> {
    let mut method = Body::new("method", &["this", "value"], &[1]);
    let value = give(&mut method);
    method.give(value);

    method
}

#[test]
fn a_row_gives_the_result_of_a_hidden_call() {
    let program = Program::new(vec![run(rows::counted(), |_| vec![]), method(|_| Operand::int(3))]);

    assert_eq!(returned(&program), Content::constant(Constant::Int(3)));
}

#[test]
fn a_row_takes_the_result_of_a_hidden_call_in_place_of_the_object() {
    let program = Program::new(vec![run(rows::written(), |_| vec![]), method(|_| text("ready"))]);

    assert_eq!(returned(&program), Content::constant(Constant::text("ready")));
}

#[test]
fn a_row_has_no_result_when_a_hidden_call_never_returns() {
    let mut failing = Body::new("method", &["this", "value"], &[1]);
    failing.end(End::Throw(text("error")));

    assert_eq!(returned(&Program::new(vec![run(rows::written(), |_| vec![]), failing])), Content::default());
}

#[test]
fn a_value_goes_out_of_a_hidden_call() {
    for row in [rows::counted(), rows::written()] {
        assert!(clock_is_in_result(vec![run(row.clone(), |_| vec![]), method(|method| method.compute(rows::clock(), &[]))]));
        assert!(!clock_is_in_result(vec![run(row, |_| vec![]), method(|_| Operand::int(3))]));
    }
}

#[test]
fn a_value_goes_into_a_hidden_call() {
    let given = |run: &mut Body<Nothing>| vec![run.compute(rows::clock(), &[])];

    assert!(clock_is_in_result(vec![run(rows::counted(), given), method(|_| Operand::Slot(1))]));
}
