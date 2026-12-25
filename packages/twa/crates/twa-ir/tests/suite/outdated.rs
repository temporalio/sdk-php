use crate::program::{Body, Program, field};
use crate::rows;
use std::collections::BTreeSet;
use twa_ir::engine::ContextId;
use twa_ir::graph::{Creation, FunctionId, Instruction, Nothing, Operand, Place};
use twa_ir::questions::{Locks, Others, Touches, outdated};
use twa_ir::values::Engine;

const TAKE: Operand = Operand::Function(FunctionId(2));
const LEFT: Operand = Operand::Slot(1);

fn names(own: Body<Nothing>) -> Vec<String> {
    let mut start = Body::new("start", &[], &[]);
    let object = start.emit(Instruction::New(Creation::Object { class: "Flow".into(), fields: vec![("stock".into(), Operand::int(1))] }));
    start.method(object, "Flow", FunctionId(1), &[]);
    let program = Program::new(vec![start, own, Body::new("lock", &[], &[])]);
    let mut engine = Engine::new(&program, &[program.entry()]);
    let touches = engine.ask(Touches::default());
    let bound = engine.bound();
    let shared: BTreeSet<_> = Others::new(&touches, [ContextId(1)]).written.into_keys().collect();
    let locks = Locks { taken: BTreeSet::from([ContextId(2)]), freed: BTreeSet::new() };

    outdated(&bound, &touches, [ContextId(1)], &shared, &locks).into_iter().map(|old| format!("{}: {}", old.line, old.name.unwrap_or_default())).collect()
}

fn read(own: &mut Body<Nothing>) {
    let stock = own.load(field(0, "stock"));
    let left = own.compute(rows::activity(), &[stock]);
    own.store(Place::slot(1), left);
}

#[test]
fn a_variable_from_before_the_lock_is_outdated() {
    let mut own = Body::new("take", &["this", "left"], &[]);
    read(&mut own);
    own.call(TAKE, &[]);
    own.store(field(0, "stock"), LEFT);

    assert_eq!(names(own), ["3: left"]);
}

#[test]
fn a_variable_from_after_the_lock_is_not_outdated() {
    let mut own = Body::new("take", &["this", "left"], &[]);
    own.call(TAKE, &[]);
    read(&mut own);
    own.store(field(0, "stock"), LEFT);

    assert_eq!(names(own), [""; 0]);
}
