use crate::names::returned;
use crate::program::{Body, Program, text};
use crate::rows;
use twa_ir::graph::{Constant, Creation, End, FunctionId, Instruction, Nothing, Operand, Parameter, Passing, Place, Site};
use twa_ir::value::{Atom, Content, Source};

const READ: FunctionId = FunctionId(1);
const SENDER: FunctionId = FunctionId(2);

fn run() -> Body<Nothing> {
    let mut run = Body::new("run", &["channel", "result", "failure"], &[]);
    let channel = run.compute(rows::channel(), &[]);
    run.store(Place::slot(0), channel.clone());
    let sender = run.emit(Instruction::New(Creation::Closure { function: SENDER, captures: vec![channel] }));
    run.compute(rows::each(), &[sender]);
    let pair = run.call(Operand::Function(READ), &[Operand::Slot(0)]);
    let result = run.compute(rows::item(), &[pair.clone(), Operand::int(0)]);
    let failure = run.compute(rows::item(), &[pair, Operand::int(1)]);
    run.store(Place::slot(1), result);
    run.store(Place::slot(2), failure);
    let is_fine = run.compute(rows::same(), &[Operand::Slot(2), Operand::NULL]);
    let (then, otherwise) = run.branch(is_fine);
    run.start(then);
    run.give(Operand::Slot(1));
    run.start(otherwise);
    run.give(Operand::Slot(2));

    run
}

fn read() -> Body<Nothing> {
    let mut read = Body::new("read", &["channel", "result", "failure"], &[0]);
    let (inner, deferred, panicked) = (read.block(), read.block(), read.block());
    let (way, error, carried) = (read.register(), read.register(), read.register());
    read.store(Place::slot(1), Operand::NULL);
    read.store(Place::slot(2), Operand::NULL);
    read.end(End::Jump(inner));
    read.start(inner);
    let message = read.suspend(Operand::Slot(0));
    let received = 4;
    let is_paid = read.compute(rows::same(), &[message, text("paid")]);
    let (then, otherwise) = read.branch(is_paid);
    let copy = |body: &mut Body<Nothing>, into, value| {
        let step = Instruction::Compute(rows::raw(), vec![value]);
        body.emit(step);
        let block = body
            .routine
            .blocks
            .iter_mut()
            .rev()
            .find(|block| block.steps.last().is_some_and(|step| step.line == u32::try_from(body.routine.registers).unwrap()));
        block.unwrap().steps.last_mut().unwrap().into = Some(into);
    };
    read.start(then);
    read.store(Place::slot(1), text("ok"));
    copy(&mut read, way, Operand::int(0));
    read.end(End::Jump(deferred));
    read.start(otherwise);
    read.compute(rows::unknown(), &[]);
    copy(&mut read, way, Operand::int(0));
    read.end(End::Jump(deferred));
    read.start(panicked);
    copy(&mut read, way, Operand::int(1));
    copy(&mut read, carried, Operand::Register(error));
    read.end(End::Jump(deferred));
    for block in [inner, received, then, otherwise] {
        read.routine.blocks[block].handler = Some(panicked);
    }
    read.routine.blocks[panicked].error = Some(error);
    read.start(deferred);
    let has_panicked = read.compute(rows::same(), &[Operand::Register(way), Operand::int(1)]);
    let (then, otherwise) = read.branch(has_panicked);
    read.start(then);
    read.store(Place::slot(2), text("panic"));
    read.end(End::Jump(otherwise));
    read.start(otherwise);
    let pair = read.compute(rows::list(), &[Operand::Slot(1), Operand::Slot(2)]);
    read.give(pair);

    read
}

fn sender() -> Body<Nothing> {
    let mut sender = Body::new("sender", &["channel"], &[]);
    sender.routine.captures.push(Parameter { slot: 0, passing: Passing::Value, is_variadic: false, default: None });
    sender.compute(rows::send(), &[Operand::Slot(0), text("paid")]);

    sender
}

#[test]
fn channel_with_a_deferred_body_and_two_results() {
    let program = Program::new(vec![run(), read(), sender()]);
    let channel = Source::Step(Site { function: FunctionId(0), block: 0, step: 0, part: 0 });
    let constants: Vec<_> = program.compared(&channel).into_values().flatten().collect();

    assert_eq!(constants, [Constant::text("paid")]);
    assert_eq!(returned(&program), Content::atoms_of([Constant::Null, Constant::text("ok"), Constant::text("panic")].map(Atom::Constant)));
}
