use crate::content::{any_text, call, int, list, text};
use std::collections::BTreeMap;
use std::rc::Rc;
use twa_ir::effect::Effect;
use twa_ir::graph::{Argument, Block, Constant, Creation, End, FunctionId, Instruction, Nothing, Operand, Parameter, Passing, Register, Routine, Row, Step};
use twa_ir::value::{Classes, Content};
use twa_ir::values::{Engine, Entry, Facts, Language, Observer, Resolution, Spot, View};
use twa_php::language::{self, Loop};
use twa_php::versions::Versions;

const RUN: FunctionId = FunctionId(0);
const LOOP: FunctionId = FunctionId(1);
const CALLBACK: FunctionId = FunctionId(2);

struct Program(BTreeMap<FunctionId, Rc<Routine<Nothing>>>);

#[derive(Default)]
struct Returned(Content);

impl Classes for Program {
    fn is_a(&self, class: &str, parent: &str) -> bool {
        language::is_a(class, parent)
    }
}

impl Language for Program {
    type Late = Nothing;

    fn routine(&self, function: FunctionId) -> Rc<Routine<Nothing>> {
        self.0[&function].clone()
    }

    fn resolve(&self, _: &Step<Nothing>, _: &Facts<'_>, _: Register) -> Resolution {
        Resolution::NoFacts
    }

    fn effect(&self, row: &Row, operands: &[Content]) -> Effect {
        language::effect(row, operands, Versions::ALL)
    }
}

impl Observer for Returned {
    fn step(&mut self, _: Spot, _: &Step<Nothing>, _: &dyn View) {}

    fn end(&mut self, spot: Spot, end: &End, view: &dyn View) {
        if let (RUN, End::Return(value)) = (spot.site.function, end) {
            self.0.join(&view.value(value).content, &mut vec![]);
        }
    }
}

fn routine(parameters: usize, steps: Vec<Instruction<Nothing>>, result: Operand) -> Routine<Nothing> {
    let registers = steps.len();
    let steps = steps.into_iter().enumerate().map(|(into, instruction)| Step { into: Some(into), instruction, line: 1 }).collect();

    Routine {
        name: "test".into(),
        slots: (0..parameters).map(|slot| format!("slot{slot}").as_str().into()).collect(),
        receiver: None,
        captures: vec![],
        parameters: (0..parameters).map(|slot| Parameter { slot, passing: Passing::Value, is_variadic: false, default: None }).collect(),
        is_coroutine: false,
        registers,
        blocks: vec![Block { steps, end: End::Return(result), line: 1, handler: None, error: None, abandon: None }],
    }
}

fn returned(form: Loop, order: &[Operand], callback_result: Operand, callback_parameters: usize, array: Content) -> Content {
    let closure = Instruction::New(Creation::Closure { function: CALLBACK, captures: vec![] });
    let call = Instruction::Call(Operand::Function(LOOP), order.iter().cloned().map(Argument::Value).collect());
    let run = routine(1, vec![closure, call], Operand::Register(1));
    let callback = routine(callback_parameters, vec![], callback_result);
    let program = Program([(RUN, run), (LOOP, form.routine()), (CALLBACK, callback)].map(|(function, routine)| (function, Rc::new(routine))).into());
    let mut engine = Engine::new(&program, &[Entry { function: RUN, receiver: None, arguments: vec![array], is_apart: false }]);
    assert!(engine.is_stable());

    engine.ask(Returned::default()).0
}

#[test]
fn a_map_gives_the_results_of_the_callback() {
    let result = returned(Loop::Map, &[Operand::Register(0), Operand::Slot(0)], Operand::text("done"), 1, list([int(1)]));

    assert_eq!(result.array().unwrap().values().flat_map(|value| value.content.constants()).collect::<Vec<_>>(), [&Constant::Absent, &Constant::text("done")]);
}

#[test]
fn a_filter_keeps_the_items() {
    let result = returned(Loop::FilterByItem, &[Operand::Slot(0), Operand::Register(0)], Operand::Slot(0), 1, list([text("a"), any_text()]));

    assert_eq!(result.array().unwrap().rest().unwrap().content, any_text());
}

#[test]
fn a_reduction_gives_the_start_or_the_last_result() {
    let order = [Operand::Slot(0), Operand::Register(0), Operand::int(7)];
    let result = returned(Loop::Reduce, &order, Operand::text("sum"), 2, list([int(1)]));

    assert_eq!(result, crate::content::either([int(7), text("sum")]));
}

#[test]
fn the_row_of_the_function_stays_for_other_forms() {
    assert!(call("array_map", &[crate::content::closure(), list([int(1)])]).calls);
}
