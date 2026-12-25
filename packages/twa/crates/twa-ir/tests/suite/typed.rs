use crate::names::returned;
use crate::program::{Body, Program, text};
use crate::rows;
use std::rc::Rc;
use twa_ir::graph::{Constant, Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Place, Row};
use twa_ir::value::{Atom, Content, Kinds};

fn field_after_two_ways(name: &str, row: Rc<Row>) -> Content {
    let field = |object: &Operand| Place::<Nothing>::value(object.clone()).with(Link::Field(text(name)));
    let mut run = Body::new("run", &["status"], &[0]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(name.into(), Operand::ABSENT)] }));
    let test = run.compute(rows::same(), &[Operand::Slot(0), Operand::NULL]);
    let (then, otherwise) = run.branch(test);
    run.start(then);
    run.store(field(&object), text("paid"));
    run.end(End::Jump(otherwise));
    run.start(otherwise);
    let value = run.emit(Instruction::Load(field(&object), row));
    run.give(value);

    returned(&Program::new(vec![run]))
}

fn constants<const N: usize>(all: [Constant; N]) -> Content {
    Content::atoms_of(all.map(Atom::Constant))
}

#[test]
fn field_with_a_type_is_never_absent_after_a_load() {
    assert_eq!(field_after_two_ways("typed", rows::careful()), constants([Constant::text("paid")]));
}

#[test]
fn field_without_a_type_can_be_null() {
    assert_eq!(field_after_two_ways("status", rows::careful()), constants([Constant::Null, Constant::text("paid")]));
}

#[test]
fn quiet_load_of_a_field_with_a_type_gives_the_absent_value() {
    assert_eq!(field_after_two_ways("typed", rows::raw()), constants([Constant::Absent, Constant::text("paid")]));
}

fn result_with_a_parameter_for(accepted: Content) -> Content {
    let mut run = Body::new("run", &["order"], &[0]);
    let handler = run.block();
    let error = run.register();
    run.routine.blocks[handler].error = Some(error);
    run.routine.blocks[0].handler = Some(handler);
    run.start(0);
    run.call(Operand::Function(FunctionId(1)), &[Operand::Slot(0)]);
    run.give(Operand::NULL);
    run.start(handler);
    run.give(text("paid"));
    let mut check = Body::new("check", &["order"], &[0]);
    check.give(Operand::NULL);

    returned(&Program::new(vec![run, check]).accepting(accepted))
}

#[test]
fn unknown_argument_of_a_parameter_with_a_class_can_raise() {
    let mut order = Content::instance("Order".into());
    order.join(&Content::constant(Constant::Null), &mut vec![]);

    assert_eq!(result_with_a_parameter_for(Content::any()), constants([Constant::Null]));
    assert_eq!(result_with_a_parameter_for(order), constants([Constant::Null, Constant::text("paid")]));
}

fn field_after_unknown_code(name: &str) -> Content {
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![(name.into(), text("open"))] }));
    run.compute(rows::unknown(), std::slice::from_ref(&object));
    let value = run.emit(Instruction::Load(Place::value(object).with(Link::Field(text(name))), rows::raw()));
    run.give(value);

    returned(&Program::new(vec![run]))
}

#[test]
fn unknown_code_does_not_remove_a_filled_field() {
    assert!(!field_after_unknown_code("filled").has(&Constant::Absent));
    assert!(field_after_unknown_code("status").has(&Constant::Absent));
}

#[test]
fn routine_sees_only_values_of_the_type_of_its_parameter() {
    let mut run = Body::new("run", &["order"], &[0]);
    let given = run.call(Operand::Function(FunctionId(1)), &[Operand::Slot(0)]);
    run.give(given);
    let mut own = Body::new("own", &["order"], &[0]);
    own.give(Operand::Slot(0));
    let array = Content::any_of(Kinds::ARRAY);

    assert_eq!(returned(&Program::new(vec![run, own]).accepting(array.clone())), array);
}
