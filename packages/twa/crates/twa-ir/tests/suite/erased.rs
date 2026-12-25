use crate::program::{Body, Program, field};
use std::collections::{BTreeMap, BTreeSet};
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, FunctionId, Instruction, Nothing, Operand};
use twa_ir::questions::{Erased, Others, Touches, erased};
use twa_ir::values::Engine;

const MAIN: ContextId = ContextId(1);
const HANDLER: ContextId = ContextId(2);

fn start() -> Body<Nothing> {
    let mut run = Body::new("start", &["this"], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "Flow".into(), fields: vec![("done".into(), Operand::bool(false))] }));
    run.method(object.clone(), "Flow", FunctionId(1), &[]);
    run.method(object, "Flow", FunctionId(2), &[]);

    run
}

fn handler() -> Body<Nothing> {
    let mut run = Body::new("handler", &["this"], &[]);
    run.store(field(0, "done"), Operand::bool(true));

    run
}

fn lines(main: Body<Nothing>) -> Vec<u32> {
    let program = Program::new(vec![start(), main, handler()]);
    let mut engine = Engine::new(&program, &[program.entry()]);
    let touches = engine.ask(Touches::default());
    let bound = engine.bound();
    let others = Others::new(&touches, [HANDLER]);
    let reads: BTreeSet<_> = touches.of(MAIN).flat_map(|touch| touch.read.clone()).collect();
    let places = bound.routine(MAIN).sites.iter().flatten();
    let conditions: BTreeMap<_, _> = places.map(|site| (*site, reads.clone())).collect();

    erased(&bound, &touches, MAIN, &others, &conditions).into_iter().map(|erased: Erased| erased.line).collect()
}

#[test]
fn a_fixed_write_after_a_wait_erases_the_data_of_a_handler() {
    let mut main = Body::new("main", &["this"], &[]);
    main.suspend(Operand::int(1));
    main.store(field(0, "done"), Operand::bool(false));
    main.load(field(0, "done"));

    assert_eq!(lines(main), [2]);
}

#[test]
fn a_write_before_each_wait_erases_nothing() {
    let mut main = Body::new("main", &["this"], &[]);
    main.store(field(0, "done"), Operand::bool(false));
    main.suspend(Operand::int(1));
    main.load(field(0, "done"));

    assert_eq!(lines(main), [0; 0]);
}
