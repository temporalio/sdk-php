use crate::program::{Body, Program};
use crate::rows;
use std::rc::Rc;
use twa_ir::engine::ContextId;
use twa_ir::graph::{BlockId, Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Place, Row, Step};
use twa_ir::questions::{At, Node, Touches, Walk, walk};
use twa_ir::values::{Bound, Engine};

const LIST: usize = 0;
const VALUE: Operand = Operand::Slot(1);
const SECOND: Operand = Operand::Function(FunctionId(1));

struct Clock<'a> {
    bound: &'a Bound,
    touches: &'a Touches,
    is_in_result: bool,
}

impl Walk for Clock<'_> {
    type Fact = Option<Node>;

    fn step(&mut self, at: At<'_>, step: &Step<Nothing>, fact: &Self::Fact) -> Vec<Self::Fact> {
        let Some(node) = fact else {
            let is_clock = matches!(&step.instruction, Instruction::Compute(row, _) if *row.name == *"clock");
            let read = step.into.filter(|_| is_clock).map(|into| Some(Node::Register(at.context, into)));

            return read.into_iter().chain([None]).collect();
        };
        let touch = at.site().and_then(|site| self.touches.at(at.context, site));

        node.after_step(self.bound, at, step, touch).into_iter().map(Some).collect()
    }

    fn enter(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Self::Fact) -> Vec<Self::Fact> {
        let Some(node) = fact else { return vec![None] };

        node.inside(self.bound, at, step, callee).into_iter().map(Some).collect()
    }

    fn leave(&mut self, at: At<'_>, step: &Step<Nothing>, callee: ContextId, fact: &Self::Fact) -> Vec<Self::Fact> {
        let Some(node) = fact else { return vec![None] };

        node.outside(at, step, callee).map(Some).into_iter().collect()
    }

    fn end(&mut self, at: At<'_>, end: &End, next: Option<BlockId>, fact: &Self::Fact) -> Vec<Self::Fact> {
        let Some(node) = fact else { return vec![None] };
        let nodes = node.after_end(at, end, next);
        self.is_in_result |= nodes.contains(&Node::Result(ContextId(0)));

        nodes.into_iter().map(Some).collect()
    }
}

pub fn clock_is_in_result(bodies: Vec<Body<Nothing>>) -> bool {
    let program = Program::new(bodies);
    let mut engine = Engine::new(&program, &[program.entry()]);
    let touches = engine.ask(Touches::default());
    let bound = engine.bound();
    let mut clock = Clock { bound: &bound, touches: &touches, is_in_result: false };
    walk(&bound, &mut clock, [(ContextId(0), None)]);

    clock.is_in_result
}

fn change_item(run: &mut Body<Nothing>, place: Place<Nothing>) {
    run.store(place, VALUE);
}

fn under_the_clock(change: impl Fn(&mut Body<Nothing>)) -> bool {
    let mut run = Body::new("run", &["list", "value", "key"], &[0, 1, 2]);
    let time = run.compute(rows::clock(), &[]);
    let test = run.compute(rows::truth(), &[time]);
    let (then, otherwise) = run.branch(test);
    run.start(then);
    change(&mut run);
    run.end(End::Jump(otherwise));
    run.start(otherwise);
    run.give(Operand::Slot(LIST));

    clock_is_in_result(vec![run])
}

#[test]
fn a_new_item_under_a_condition_makes_the_list_depend_on_the_condition() {
    assert!(under_the_clock(|run| change_item(run, Place::slot(LIST).with(Link::Append))));
}

#[test]
fn an_item_at_an_unknown_key_under_a_condition_makes_the_list_depend_on_the_condition() {
    assert!(under_the_clock(|run| change_item(run, Place::slot(LIST).with(Link::Index(Operand::Slot(2))))));
}

#[test]
fn an_item_at_a_known_key_under_a_condition_does_not_decide_the_other_items() {
    assert!(!under_the_clock(|run| change_item(run, Place::slot(LIST).with(Link::Index(Operand::text("a"))))));
}

#[test]
fn an_item_of_an_inner_list_under_a_condition_does_not_decide_the_other_items() {
    assert!(!under_the_clock(|run| change_item(run, Place::slot(LIST).with(Link::Index(Operand::text("a"))).with(Link::Append))));
}

#[test]
fn an_erased_item_at_an_unknown_key_under_a_condition_makes_the_list_depend_on_the_condition() {
    assert!(under_the_clock(|run| {
        run.emit(Instruction::Unset(Place::slot(LIST).with(Link::Index(Operand::Slot(2)))));
    }));
}

#[test]
fn an_erased_item_at_a_known_key_under_a_condition_does_not_decide_the_other_items() {
    assert!(!under_the_clock(|run| {
        run.emit(Instruction::Unset(Place::slot(LIST).with(Link::Index(Operand::text("a")))));
    }));
}

#[test]
fn a_result_of_a_row_depends_on_the_answer_of_the_callback() {
    let mut run = Body::new("run", &[], &[]);
    let closure = run.emit(Instruction::New(Creation::Closure { function: FunctionId(1), captures: vec![] }));
    let sorted = run.compute(rows::sort(), &[Operand::NULL, closure]);
    run.give(sorted);
    let mut callback = Body::new("callback", &[], &[]);
    let time = callback.compute(rows::clock(), &[]);
    callback.give(time);

    assert!(clock_is_in_result(vec![run, callback]));
}

fn taken(from: fn() -> Rc<Row>) -> bool {
    let mut run = Body::new("run", &[], &[]);
    let generator = run.call(SECOND, &[]);
    let value = run.compute(from(), &[generator]);
    run.give(value);
    let mut own = Body::new("generator", &[], &[]);
    own.routine.is_coroutine = true;
    let time = own.compute(rows::clock(), &[]);
    own.suspend(time);

    clock_is_in_result(vec![run, own])
}

#[test]
fn a_value_that_a_coroutine_gives_goes_to_the_row_that_takes_it() {
    assert!(taken(rows::current));
}

#[test]
fn a_value_that_a_coroutine_gives_does_not_go_to_a_different_row() {
    assert!(!taken(rows::valid));
}
