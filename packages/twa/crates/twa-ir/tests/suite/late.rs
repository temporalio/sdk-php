use crate::program::{Body, Program, field, text};
use crate::rows;
use std::fmt::{Display, Formatter, Result};
use twa_ir::graph::{Base, Constant, Creation, End, FunctionId, Instruction, Key, LateBase, LateForm, Nothing, Operand, Place, Reach, Register, Step};
use twa_ir::value::{Atom, Content, Source};
use twa_ir::values::{Engine, Facts, Resolution};

#[derive(Clone, Debug)]
struct Named(Operand);

#[derive(Clone, Debug)]
struct Prepare(Operand);

impl Display for Named {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        write!(formatter, "named {}", self.0)
    }
}

impl Display for Prepare {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> Result {
        write!(formatter, "prepare {}", self.0)
    }
}

impl LateBase for Named {
    fn operands(&self) -> Vec<&Operand> {
        vec![&self.0]
    }
}

impl LateForm for Prepare {
    type Base = Named;

    fn operands(&self) -> Vec<&Operand> {
        vec![&self.0]
    }

    fn places(&self) -> Vec<&Place<Self>> {
        vec![]
    }
}

fn resolve(step: &Step<Prepare>, facts: &Facts<'_>, _: Register) -> Resolution {
    let name = |operand: &Operand| match facts.value(operand).content.single() {
        Some(Atom::Constant(Constant::Text(text))) => Some(text.to_vec()),
        _ => None,
    };
    let instruction = match &step.instruction {
        Instruction::Late(Prepare(target)) if name(target).as_deref() == Some(b"check") => {
            Instruction::Compute(rows::raw(), vec![Operand::Function(FunctionId(1))])
        }
        Instruction::Store(Place { base: Base::Late(Named(slot)), .. }, value) if name(slot).as_deref() == Some(b"status") => {
            Instruction::Store(Place::slot(0), value.clone())
        }
        _ => Instruction::<Nothing>::Unknown { kind: "name".into(), reason: "a name that is not known".into(), reach: Reach::Frame },
    };

    Resolution::Steps(vec![Step { into: step.into, instruction, line: step.line }])
}

fn program(name: &str) -> Program<Prepare> {
    let mut run = Body::new("run", &["status", "copy"], &[1]);
    run.store(Base::Late(Named(text("status"))).into(), Operand::Slot(1));
    let target = run.emit(Instruction::Late(Prepare(text(name))));
    run.call(target, &[Operand::Slot(0)]);
    let mut check = Body::new("check", &["value"], &[0]);
    let test = check.compute(rows::same(), &[Operand::Slot(0), text("paid")]);
    check.give(test);

    Program::with(vec![run, check], resolve)
}

#[test]
fn name_that_the_facts_know() {
    let program = program("check");
    let constants: Vec<_> = program.compared(&Source::Argument(FunctionId(0), 0)).into_values().flatten().collect();

    assert_eq!(constants, [Constant::text("paid")]);
}

#[test]
fn bound_graph_has_the_target() {
    let program = program("check");
    let engine = Engine::new(&program, &[program.entry()]);
    let bound = engine.bound();
    let names: Vec<_> = bound.routines().map(|routine| &*routine.routine.name).collect();
    let run = bound.routines().next().unwrap();

    assert_eq!(names, ["run", "check"]);
    assert_eq!(run.calls.len(), 1);
    assert_eq!(run.routine.blocks[0].steps[0].instruction.to_string(), "store s0 s1");
}

#[test]
fn name_that_the_facts_do_not_know() {
    let program = program("other");
    let engine = Engine::new(&program, &[program.entry()]);

    assert_eq!(engine.bound().routines().count(), 1);
}

fn target_in_a_field(step: &Step<Prepare>, facts: &Facts<'_>, _: Register) -> Resolution {
    let Instruction::Late(Prepare(object)) = &step.instruction else { return Resolution::Steps(vec![]) };
    let is_check = facts.field(object, &Key::text("name")).content == Content::atom(Atom::Constant(Constant::text("check")));
    let instruction = if is_check {
        Instruction::<Nothing>::Compute(rows::raw(), vec![Operand::Function(FunctionId(1))])
    } else {
        Instruction::Unknown { kind: "name".into(), reason: "a name that is not known".into(), reach: Reach::Frame }
    };

    Resolution::Steps(vec![Step { into: step.into, instruction, line: step.line }])
}

#[test]
fn name_in_a_field_of_an_object() {
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "Stub".into(), fields: vec![("name".into(), text("check"))] }));
    let target = run.emit(Instruction::Late(Prepare(object)));
    run.call(target, &[]);
    let mut check = Body::new("check", &[], &[]);
    check.give(Operand::NULL);
    let program = Program::with(vec![run, check], target_in_a_field);
    let engine = Engine::new(&program, &[program.entry()]);
    let bound = engine.bound();
    let names: Vec<_> = bound.routines().map(|routine| &*routine.routine.name).collect();

    assert_eq!(names, ["run", "check"]);
}

#[test]
fn test_of_a_field_gives_one_name_of_two_objects() {
    let mut run = Body::new("run", &["order", "object"], &[0]);
    let test = run.compute(rows::same(), &[Operand::Slot(0), Operand::NULL]);
    let (then, otherwise) = run.branch(test);
    let next = run.block();
    for (block, name) in [(then, "check"), (otherwise, "other")] {
        run.start(block);
        let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![("name".into(), text(name))] }));
        run.store(Place::slot(1), object);
        run.end(End::Jump(next));
    }
    run.start(next);
    let name = run.load(field(1, "name"));
    let test = run.compute(rows::same(), &[name, text("check")]);
    let (is_check, is_other) = run.branch(test);
    run.start(is_check);
    let target = run.emit(Instruction::Late(Prepare(Operand::Slot(1))));
    run.call(target, &[]);
    run.give(Operand::NULL);
    run.start(is_other);
    run.give(Operand::NULL);
    let program = Program::with(vec![run, Body::new("check", &[], &[])], target_in_a_field);
    let engine = Engine::new(&program, &[program.entry()]);
    let bound = engine.bound();
    let names: Vec<_> = bound.routines().map(|routine| &*routine.routine.name).collect();

    assert_eq!(names, ["run", "check"]);
}
