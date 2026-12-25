use crate::program::{Body, Program};
use twa_ir::graph::{Constant, FunctionId, Instruction, Nothing, Operand, Parameter, Passing, Place, Reach, Step};
use twa_ir::value::Content;
use twa_ir::values::{Observer, Spot, View};

const CHANGE: FunctionId = FunctionId(1);

#[derive(Default)]
struct FirstOfChange(Content);

impl Observer for FirstOfChange {
    fn step(&mut self, spot: Spot, step: &Step<Nothing>, view: &dyn View) {
        if let Instruction::Unknown { reach: Reach::Values(values), .. } = &step.instruction
            && spot.site.function == CHANGE
        {
            self.0 = view.value(&values[0]).content;
        }
    }
}

fn unknown(body: &mut Body<Nothing>, reach: Reach<Nothing>) -> Operand {
    body.emit(Instruction::Unknown { kind: "test".into(), reason: "test".into(), reach })
}

#[test]
fn two_unknown_references_can_be_one_variable() {
    let mut run = Body::new("run", &[], &[]);
    let (first, second) = (unknown(&mut run, Reach::Nothing), unknown(&mut run, Reach::Nothing));
    run.call(Operand::Function(CHANGE), &[first, second]);
    let mut change = Body::new("change", &["first", "second"], &[]);
    for slot in 0..2 {
        change.routine.parameters.push(Parameter { slot, passing: Passing::Cell, is_variadic: false, default: None });
    }
    change.store(Place::slot(0), Operand::int(1));
    change.store(Place::slot(1), Operand::int(2));
    let read = change.load(Place::slot(0));
    unknown(&mut change, Reach::Values(vec![read]));

    let content = Program::new(vec![run, change]).ask(FirstOfChange::default()).0;

    assert!(content.has(&Constant::Int(1)));
    assert!(content.has(&Constant::Int(2)));
}
