use crate::program::{Body, Program};
use crate::rows;
use twa_ir::graph::{Creation, End, FunctionId, Instruction, Nothing, Operand, Parameter, Passing, Place, Reach, Step};
use twa_ir::values::{Observer, Spot, View};

const OBJECTS: usize = 5;
const CHANGE: FunctionId = FunctionId(1);
const METHOD: FunctionId = FunctionId(2);
const LATER: FunctionId = FunctionId(3);

#[derive(Default)]
struct HasCells(bool);

impl Observer for HasCells {
    fn step(&mut self, spot: Spot, _: &Step<Nothing>, view: &dyn View) {
        self.0 |= spot.site.function == METHOD && view.state().slots()[0].content.has_cells();
    }
}

fn object(body: &mut Body<Nothing>, class: &str) -> Operand {
    body.emit(Instruction::New(Creation::Object { class: class.into(), fields: vec![] }))
}

fn unknown(body: &mut Body<Nothing>, reach: Reach<Nothing>) -> Operand {
    body.emit(Instruction::Unknown { kind: "test".into(), reason: "test".into(), reach })
}

fn change() -> Body<Nothing> {
    let mut change = Body::new("change", &["object"], &[0]);
    change.load(Place::slot(0));
    for _ in 0..OBJECTS {
        let own = object(&mut change, "B");
        change.store(Place::slot(0), own);
        let test = unknown(&mut change, Reach::Nothing);
        let is_int = change.compute(rows::is_int(), &[test]);
        let next = change.block();
        change.end(End::Branch { condition: is_int, then: 0, otherwise: next });
        change.start(next);
    }

    change
}

#[test]
fn method_of_an_object_that_a_start_gives_away_gets_a_later_cell() {
    let mut run = Body::new("run", &["value"], &[]);
    for _ in 0..OBJECTS {
        let own = object(&mut run, "A");
        run.call(Operand::Function(CHANGE), &[own]);
    }
    run.call(Operand::Function(LATER), &[]);
    let cell = run.emit(Instruction::Refer(Place::slot(0)));
    unknown(&mut run, Reach::Values(vec![cell]));
    let mut method = Body::new("method", &["value"], &[]);
    method.routine.parameters.push(Parameter { slot: 0, passing: Passing::Cell, is_variadic: false, default: None });
    method.compute(rows::is_int(), &[Operand::NULL]);
    let program = Program::new(vec![run, change(), method, Body::new("later", &[], &[])]).with_methods(vec![METHOD]);

    assert!(program.ask(HasCells::default()).0);
}
