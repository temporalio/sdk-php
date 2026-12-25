use crate::program::{Body, Program};
use crate::rows;
use twa_ir::effect::Read;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, FunctionId, Instruction, Operand, Place, Site};
use twa_ir::questions::{Reading, Reads};

const SECOND: FunctionId = FunctionId(1);
const THIRD: FunctionId = FunctionId(2);

fn first_step(function: FunctionId) -> Site {
    Site { function, block: 0, step: 0, part: 0 }
}

fn reader(row: std::rc::Rc<twa_ir::graph::Row>) -> Body<twa_ir::graph::Nothing> {
    let mut body = Body::new("reader", &["this"], &[]);
    let value = body.compute(row, &[]);
    body.give(value);

    body
}

#[test]
fn clock_in_a_method_and_random_in_a_closure() {
    let mut run = Body::new("run", &["this"], &[]);
    let this = run.load(Place::slot(0));
    run.method(this, "Flow", SECOND, &[]);
    let closure = run.emit(Instruction::New(Creation::Closure { function: THIRD, captures: vec![] }));
    run.compute(rows::each(), &[closure]);
    let program = Program::new(vec![run, reader(rows::clock()), reader(rows::random())]);
    let found: Vec<_> = program.ask(Reads::default()).found.into_iter().collect();

    assert_eq!(
        found,
        [
            Reading { context: ContextId(1), site: first_step(SECOND), line: 1, row: "clock".into(), read: Read::Clock, is_certain: true },
            Reading { context: ContextId(2), site: first_step(THIRD), line: 1, row: "random".into(), read: Read::Random, is_certain: true },
        ]
    );
}

#[test]
fn clock_in_a_way_that_cannot_run() {
    let mut run = Body::new("run", &["this"], &[]);
    let (then, otherwise) = run.branch(Operand::bool(false));
    run.start(then);
    run.compute(rows::clock(), &[]);
    run.start(otherwise);
    run.give(Operand::NULL);

    assert_eq!(Program::new(vec![run]).ask(Reads::default()).found.len(), 0);
}
