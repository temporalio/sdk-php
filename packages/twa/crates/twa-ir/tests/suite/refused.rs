use crate::names::returned;
use crate::program::{Body, Program, text};
use crate::rows;
use twa_ir::graph::{Argument, Constant, End, FunctionId, Instruction, Link, Nothing, Operand, Parameter, Passing, Place, Reach};
use twa_ir::value::{Atom, Content, Kinds};

fn item(key: Operand) -> Place<Nothing> {
    Place::slot(0).with(Link::Index(key))
}

fn array(run: &mut Body<Nothing>, items: Vec<(Operand, Operand)>) -> Operand {
    let operands: Vec<_> = items.into_iter().flat_map(|(key, value)| [key, value]).collect();

    run.compute(rows::map(), &operands)
}

fn raises(step: impl Fn(&mut Body<Nothing>, Operand)) -> bool {
    let mut run = Body::new("run", &["items"], &[]);
    let items = array(&mut run, vec![(Operand::int(0), text("paid"))]);
    run.store(Place::slot(0), items.clone());
    let (handler, error) = (run.block(), run.register());
    run.routine.blocks[handler].error = Some(error);
    let body = run.block();
    run.routine.blocks[body].handler = Some(handler);
    run.end(End::Jump(body));
    run.start(body);
    step(&mut run, items);
    run.give(Operand::NULL);
    run.start(handler);
    run.give(text("raised"));

    returned(&Program::new(vec![run])).has(&Constant::text("raised"))
}

#[test]
fn array_is_no_key() {
    assert!(raises(|run, items| drop(run.load(item(items)))));
    assert!(raises(|run, items| drop(run.store(item(items), Operand::NULL))));
    assert!(raises(|run, items| drop(run.emit(Instruction::Unset(item(items))))));
    assert!(raises(|run, items| drop(array(run, vec![(items, Operand::NULL)]))));
    assert!(raises(|run, items| drop(run.compute(rows::item(), &[items.clone(), items]))));
    assert!(!raises(|run, _| drop(run.load(item(text("status"))))));
}

#[test]
fn array_with_the_largest_key_refuses_a_new_item() {
    let append = || Place::slot(0).with(Link::Append);

    assert!(!raises(|run, _| drop(run.store(append(), Operand::NULL))));
    assert!(raises(|run, _| {
        run.store(item(Operand::int(i64::MAX)), Operand::NULL);
        run.store(append(), Operand::NULL);
    }));
}

#[test]
fn reference_to_an_absent_value_is_null() {
    let mut run = Body::new("run", &["status"], &[]);
    let cell = run.emit(Instruction::Refer(Place::slot(0)));
    let status = run.emit(Instruction::Load(Place::value(cell), rows::raw()));
    run.give(status);

    assert_eq!(returned(&Program::new(vec![run])), Content::constant(Constant::Null));
}

#[test]
fn store_into_a_text_gives_a_part_of_the_value() {
    let mut run = Body::new("run", &["status"], &[]);
    run.store(Place::slot(0), text("paid"));
    let stored = run.store(item(Operand::int(1)), text("xyz"));
    run.give(stored);

    assert_eq!(returned(&Program::new(vec![run])), Content::any_of(Kinds::TEXT));
}

#[test]
fn unknown_code_with_the_frame_can_remove_a_slot() {
    let mut run = Body::new("run", &["status"], &[]);
    run.store(Place::slot(0), text("paid"));
    run.emit(Instruction::Unknown { kind: "name".into(), reason: "a name that is not known".into(), reach: Reach::Frame });
    let status = run.emit(Instruction::Load(Place::slot(0), rows::raw()));
    run.give(status);

    assert!(returned(&Program::new(vec![run])).has(&Constant::Absent));
}

fn call_raises(is_variadic: bool, arguments: impl Fn(&mut Body<Nothing>) -> Vec<Argument>) -> bool {
    let mut default = Body::new("default", &[], &[]);
    default.give(Operand::NULL);
    let mut own = Body::new("own", &["order", "status"], &[]);
    let parameter = |slot, is_variadic| Parameter { slot, passing: Passing::Value, is_variadic, default: Some(FunctionId(2)) };
    own.routine.parameters = vec![parameter(0, false), parameter(1, is_variadic)];
    own.give(Operand::NULL);
    let mut run = Body::new("run", &[], &[]);
    let (handler, error) = (run.block(), run.register());
    run.routine.blocks[handler].error = Some(error);
    run.routine.blocks[0].handler = Some(handler);
    let arguments = arguments(&mut run);
    run.emit(Instruction::Call(Operand::Function(FunctionId(1)), arguments));
    run.give(Operand::NULL);
    run.start(handler);
    run.give(text("raised"));

    returned(&Program::new(vec![run, own, default])) != Content::atom(Atom::Constant(Constant::Null))
}

#[test]
fn named_argument_needs_a_free_parameter() {
    let named = |name: &str| Argument::Named(name.into(), text("paid"));
    let value = || Argument::Value(text("paid"));

    assert!(!call_raises(false, |_| vec![value(), named("status")]));
    assert!(call_raises(false, |_| vec![value(), named("order")]));
    assert!(call_raises(false, |_| vec![named("order"), named("order")]));
    assert!(call_raises(false, |_| vec![named("total")]));
    assert!(!call_raises(true, |_| vec![named("total")]));
}

#[test]
fn item_with_a_name_needs_a_free_parameter() {
    let spread = |run: &mut Body<Nothing>, name: &str| vec![Argument::Value(text("paid")), Argument::Spread(array(run, vec![(text(name), text("paid"))]))];

    assert!(!call_raises(false, |run| spread(run, "status")));
    assert!(call_raises(false, |run| spread(run, "order")));
    assert!(call_raises(false, |run| spread(run, "total")));
    assert!(call_raises(false, |_| vec![Argument::Spread(text("paid"))]));
    assert!(call_raises(false, |run| {
        let items = vec![(text("status"), text("paid")), (Operand::int(0), text("paid"))];

        vec![Argument::Spread(array(run, items))]
    }));
}
