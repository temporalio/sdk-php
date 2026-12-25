use crate::program::{Body, Program, field, text};
use crate::rows;
use std::time::Instant;
use twa_ir::graph::{BlockId, End, FunctionId, Nothing, Operand, Place};
use twa_ir::questions::{Compared, Reads};
use twa_ir::values::Engine;

const STEPS: usize = 10_000;
const LOCALS: usize = 18;

fn body(index: usize, functions: usize, steps: usize) -> Body<Nothing> {
    let names: Vec<_> = (0..LOCALS).map(|slot| format!("local{slot}")).collect();
    let slots: Vec<_> = ["this", "input"].into_iter().chain(names.iter().map(String::as_str)).collect();
    let mut body = Body::new(&format!("routine{index}"), &slots, &[1]);
    let handler = body.block();
    let error = body.register();
    body.routine.blocks[handler].error = Some(error);
    let start = body.block();
    body.end(End::Jump(start));
    body.start(start);
    let mut header = start;
    let mut part = 0;
    while body.routine.blocks.iter().map(|block| block.steps.len()).sum::<usize>() < steps {
        header = segment(&mut body, part, header, index, functions);
        part += 1;
    }
    body.give(Operand::Slot(2));
    for block in start..body.routine.blocks.len() {
        body.routine.blocks[block].handler = (block / 40 % 2 == 0).then_some(handler);
    }
    body.start(handler);
    body.give(Operand::Register(error));

    body
}

fn segment(body: &mut Body<Nothing>, part: usize, header: BlockId, index: usize, functions: usize) -> BlockId {
    let local = 2 + part % LOCALS;
    let property = ["state", "count", "items", "result"][part % 4];
    let own = body.load(field(0, property));
    let test = body.compute(rows::same(), &[own.clone(), text(["paid", "open", "late"][part % 3])]);
    let (then, otherwise) = body.branch(test);
    let after = body.block();
    body.start(then);
    let promise = body.compute(rows::activity(), &[own, Operand::Slot(1)]);
    let result = body.suspend(promise);
    let item = body.compute(rows::item(), &[result, text("status")]);
    body.store(Place::slot(local), item);
    body.end(End::Jump(after));
    body.start(otherwise);
    let sum = body.compute(rows::add(), &[Operand::Slot(local), Operand::int(1)]);
    body.store(field(0, property), sum);
    if index + 1 < functions && part.is_multiple_of(5) {
        let this = body.load(Place::slot(0));
        let target = u32::try_from(index + 1 + part % (functions - index - 1)).unwrap();
        let value = body.method(this, "Flow", FunctionId(target), &[Operand::Slot(local)]);
        body.store(Place::slot(local), value);
    }
    body.end(End::Jump(after));
    body.start(after);
    if !part.is_multiple_of(6) {
        return header;
    }
    let value = body.load(Place::slot(local));
    let test = body.compute(rows::is_set(), &[value]);
    let next = body.block();
    body.end(End::Branch { condition: test, then: header, otherwise: next });
    body.start(next);

    next
}

fn measure(functions: usize) {
    let program = Program::new((0..functions).map(|index| body(index, functions, STEPS / functions)).collect());
    let steps: usize = program.routines.values().flat_map(|routine| &routine.blocks).map(|block| block.steps.len() + 1).sum();
    let start = Instant::now();
    let mut engine = Engine::new(&program, &[program.entry()]);
    let fixed = start.elapsed();
    assert!(engine.is_stable());
    let reads = engine.ask(Reads::default()).found.len();
    let compared = format!("{:?}", engine.ask(Compared::default())).len();
    let contexts = engine.bound().routines().count();
    println!(
        "{functions} routines, {steps} steps, {contexts} contexts: {fixed:?}, with two questions and the bound graph {:?} ({reads} {compared})",
        start.elapsed()
    );
}

#[test]
#[ignore = "prints a time"]
fn time_of_a_large_graph() {
    [1, 10, 200].into_iter().for_each(measure);
}
