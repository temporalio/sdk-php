use crate::names::{Returned, returned};
use crate::program::{Body, Program, text};
use crate::rows;
use std::collections::BTreeSet;
use std::rc::Rc;
use twa_ir::graph::{Base, Constant, Creation, End, FunctionId, Instruction, Key, Link, Nothing, Operand, Place, Reach, Step};
use twa_ir::value::{Content, Origin, Origins, Source};
use twa_ir::values::{Engine, LEFT_OUT, Observer, Spot, View};

const HEAVY: FunctionId = FunctionId(1);
const VISITS: u64 = 20;
const FEW_VISITS: u64 = 3;

#[derive(Default)]
struct Paths(usize);

impl Observer for Paths {
    fn step(&mut self, _: Spot, _: &Step<Nothing>, view: &dyn View) {
        self.0 = view.state().slots().iter().map(|value| value.origins.iter().count()).chain([self.0]).max().unwrap();
    }
}

fn unknown(body: &mut Body<Nothing>) -> Operand {
    body.emit(Instruction::Unknown { kind: "test".into(), reason: "test".into(), reach: Reach::Nothing })
}

fn repeat(body: &mut Body<Nothing>, step: impl Fn(&mut Body<Nothing>)) {
    let start = body.block();
    body.end(End::Jump(start));
    body.start(start);
    step(body);
    let test = unknown(body);
    let is_int = body.compute(rows::is_int(), &[test]);
    let next = body.block();
    body.end(End::Branch { condition: is_int, then: start, otherwise: next });
    body.start(next);
}

fn count_up(body: &mut Body<Nothing>) {
    let items = body.load(Place::slot(0));
    let list = body.compute(rows::list(), &[items]);
    body.store(Place::slot(0).with(Link::Append), list);
}

fn calls_a_heavy_routine() -> Program {
    let mut run = Body::new("run", &["items"], &[0]);
    let items = run.load(Place::slot(0));
    let result = run.call(Operand::Function(HEAVY), &[items]);
    run.give(result);
    let mut heavy = Body::new("heavy", &["items"], &[0]);
    for _ in 0..5 {
        repeat(&mut heavy, count_up);
    }
    heavy.give(text("done"));

    Program::new(vec![run, heavy])
}

#[test]
fn routine_with_too_much_work_loses_its_body() {
    let program = calls_a_heavy_routine();
    let engine = Engine::within(VISITS, &program, &[program.entry()]);
    let bound = engine.bound();
    let heavy = bound.routines().find(|own| own.key.function == HEAVY).unwrap();

    assert_eq!(*engine.left_out(), BTreeSet::from([HEAVY]));
    assert_eq!(heavy.routine.blocks.len(), 1);
    assert!(matches!(&heavy.routine.blocks[0].steps[0].instruction, Instruction::Unknown { kind, .. } if **kind == *LEFT_OUT));
    assert!(engine.is_stable());
}

#[test]
fn routine_with_little_work_keeps_its_body() {
    let program = calls_a_heavy_routine();

    assert_eq!(*Engine::new(&program, &[program.entry()]).left_out(), BTreeSet::new());
    assert_eq!(returned(&program), Content::constant(Constant::text("done")));
}

#[test]
fn entry_with_too_much_work_keeps_its_body() {
    let mut run = Body::new("run", &["items"], &[0]);
    for _ in 0..5 {
        repeat(&mut run, count_up);
    }
    run.give(text("done"));
    let program = Program::new(vec![run]);
    let engine = Engine::within(FEW_VISITS, &program, &[program.entry()]);

    assert_eq!(*engine.left_out(), BTreeSet::new());
    assert!(engine.bound().routines().next().unwrap().reached.iter().all(|is_reached| *is_reached));
}

fn returned_within(visits: u64, program: &Program) -> Content {
    let mut engine = Engine::within(visits, program, &[program.entry()]);

    engine.ask(Returned::default()).0.remove(&FunctionId(0)).unwrap()
}

#[test]
fn value_that_changes_in_an_entry_with_too_much_work_is_open() {
    let mut run = Body::new("run", &["status", "last"], &[]);
    run.store(Place::slot(0), text("new"));
    repeat(&mut run, |run| {
        let status = run.load(Place::slot(0));
        run.store(Place::slot(1), status);
        run.store(Place::slot(0), text("paid"));
    });
    let last = run.load(Place::slot(1));
    run.give(last);
    let program = Program::new(vec![run]);

    assert!(!returned_within(VISITS, &program).is_open());
    assert!(returned_within(FEW_VISITS, &program).is_open());
}

#[test]
fn object_that_an_open_value_forgets_can_change() {
    let mut run = Body::new("run", &["order"], &[]);
    let order = || Instruction::New(Creation::Object { class: "Order".into(), fields: vec![("status".into(), text("new"))] });
    let (object, other) = (run.emit(order()), run.emit(order()));
    let status = |order: &Operand| Place::value(order.clone()).with(Link::Field(text("status")));
    run.store(Place::slot(0), other);
    repeat(&mut run, |run| {
        let order = run.load(Place::slot(0));
        run.store(status(&order), text("paid"));
        run.store(Place::slot(0), object.clone());
    });
    let seen = run.load(status(&object));
    run.give(seen);

    assert!(returned_within(FEW_VISITS, &Program::new(vec![run])).has(&Constant::text("paid")));
}

#[test]
fn routine_that_loses_its_body_can_change_a_global() {
    let total = || Place { base: Base::Global("total".into()), links: vec![] };
    let mut program = calls_a_heavy_routine();
    let mut run = Body::new("run", &["items"], &[0]);
    let items = run.load(Place::slot(0));
    run.store(total(), text("new"));
    run.call(Operand::Function(HEAVY), &[items]);
    let seen = run.load(total());
    run.give(seen);
    program.routines.insert(FunctionId(0), Rc::new(run.routine));

    assert!(returned_within(VISITS, &program).has(&Constant::text("paid")));
}

#[test]
fn routine_that_loses_its_body_can_make_a_reference() {
    let mut program = calls_a_heavy_routine();
    let mut run = Body::new("run", &["items"], &[0]);
    let object = run.emit(Instruction::New(Creation::Object { class: "Order".into(), fields: vec![] }));
    let field = |name| Place::value(object.clone()).with(Link::Field(text(name)));
    run.call(Operand::Function(HEAVY), std::slice::from_ref(&object));
    let status = run.load(field("status"));
    let is_null = run.compute(rows::same(), &[status, Operand::NULL]);
    let (then, otherwise) = run.branch(is_null);
    run.start(then);
    run.store(field("other"), text("paid"));
    let status = run.load(field("status"));
    run.give(status);
    run.start(otherwise);
    run.give(Operand::NULL);
    program.routines.insert(FunctionId(0), Rc::new(run.routine));

    assert!(returned_within(VISITS, &program).has(&Constant::text("paid")));
}

#[test]
fn whole_value_stays_beside_its_paths() {
    let whole = Origin::from(Source::Outside);
    let paths = (0..9).map(|key| Origin { path: vec![Key::Int(key)], ..whole.clone() });
    let below = Origin { is_below: true, ..whole.clone() };

    assert_eq!([whole.clone(), below.clone()].into_iter().collect::<Origins>().iter().count(), 2);
    assert_eq!(paths.chain([whole.clone()]).collect::<Origins>().iter().cloned().collect::<Vec<_>>(), [whole, below]);
}

#[test]
fn one_value_has_few_paths_of_one_source() {
    let mut run = Body::new("run", &["value"], &[0]);
    repeat(&mut run, |run| {
        for key in 0..5 {
            let item = run.load(Place::slot(0).with(Link::Index(Operand::int(key))));
            let test = unknown(run);
            let is_int = run.compute(rows::is_int(), &[test]);
            let (then, otherwise) = run.branch(is_int);
            run.start(then);
            run.store(Place::slot(0), item);
            run.end(End::Jump(otherwise));
            run.start(otherwise);
        }
    });
    let value = run.load(Place::slot(0));
    run.compute(rows::same(), &[value, text("paid")]);
    let program = Program::new(vec![run]);
    let whole = Origin::from(Source::Argument(FunctionId(0), 0));

    assert_eq!(program.compared(&whole.source).get(&whole), Some(&BTreeSet::from([Constant::text("paid")])));
    assert!(program.ask(Paths::default()).0 <= 10);
}
