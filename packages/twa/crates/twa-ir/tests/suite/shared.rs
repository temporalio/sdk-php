use crate::names::returned;
use crate::program::{Body, Program, text};
use crate::rows;
use twa_ir::graph::{Base, Constant, Creation, End, FunctionId, Instruction, Link, Nothing, Operand, Place, Reach};
use twa_ir::value::{Atom, Content, Kinds};

fn through(pointer: &Operand) -> Place<Nothing> {
    Base::Value(pointer.clone()).into()
}

fn content(run: Body<Nothing>) -> Content {
    returned(&Program::new(vec![run]))
}

#[test]
fn write_to_a_cell_changes_the_answer_about_a_list_with_it() {
    let mut run = Body::new("run", &["value"], &[0]);
    let cell = run.emit(Instruction::Refer(Place::slot(0)));
    let list = run.compute(rows::list(), &[cell]);
    let first = run.compute(rows::element_of(), &[text("paid"), list.clone()]);
    let (then, otherwise) = run.branch(first);
    run.start(then);
    run.give(Operand::NULL);
    run.start(otherwise);
    run.store(Place::slot(0), text("paid"));
    let second = run.compute(rows::element_of(), &[text("paid"), list]);
    run.give(second);

    assert!(content(run).has(&Constant::Bool(true)));
}

#[test]
fn unknown_code_changes_an_object_that_a_routine_loses() {
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![("status".into(), text("paid"))] }));
    let status = || through(&object).with(Link::Field(text("status")));
    run.load(status());
    let (start, next, end) = (run.block(), run.block(), run.block());
    run.end(End::Jump(start));
    run.start(start);
    let nothing = Instruction::Unknown { kind: "test".into(), reason: "test".into(), reach: Reach::Values(vec![]) };
    run.emit(nothing);
    let seen = run.load(status());
    run.end(End::Jump(next));
    run.start(next);
    run.call(Operand::Function(FunctionId(1)), std::slice::from_ref(&object));
    let test = run.emit(Instruction::Unknown { kind: "test".into(), reason: "test".into(), reach: Reach::Nothing });
    let is_int = run.compute(rows::is_int(), &[test]);
    run.end(End::Branch { condition: is_int, then: start, otherwise: end });
    run.start(end);
    run.give(seen);
    let mut lose = Body::new("lose", &["object"], &[0]);
    let own = lose.load(Place::slot(0));
    (0..5).fold(own, |item, _| lose.compute(rows::list(), &[item]));

    assert_eq!(returned(&Program::new(vec![run, lose])).kinds(), Kinds::ALL);
}

#[test]
fn object_in_a_deep_list_can_change() {
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![("status".into(), text("paid"))] }));
    let list = (0..5).fold(object.clone(), |item, _| run.compute(rows::list(), &[item]));
    let same = (0..5).fold(list, |list, _| run.compute(rows::item(), &[list, Operand::int(0)]));
    run.store(through(&same).with(Link::Field(text("status"))), text("open"));
    let status = run.load(through(&object).with(Link::Field(text("status"))));
    run.give(status);

    assert!(content(run).has(&Constant::text("open")));
}

#[test]
fn second_reference_to_an_item_of_an_unknown_list_can_be_the_first_cell() {
    let mut run = Body::new("run", &["list"], &[0]);
    for empty in [Operand::NULL, Operand::bool(false)] {
        let value = run.load(Place::slot(0));
        let test = run.compute(rows::same(), &[value, empty]);
        let (then, otherwise) = run.branch(test);
        run.start(then);
        run.give(Operand::NULL);
        run.start(otherwise);
    }
    let item = Place::slot(0).with(Link::Index(Operand::int(0)));
    let first = run.emit(Instruction::Refer(item.clone()));
    run.store(through(&first), text("paid"));
    let second = run.emit(Instruction::Refer(item));
    run.give(second);
    let cells = content(run).atoms().iter().filter(|atom| matches!(atom, Atom::Cell(_))).count();

    assert_eq!(cells, 2);
}

#[test]
fn second_object_of_one_place_has_no_field_yet() {
    let status = |object: &Operand| through(object).with(Link::Field(text("status")));
    let mut run = Body::new("run", &[], &[]);
    let first = run.call(Operand::Function(FunctionId(1)), &[]);
    run.store(status(&first), text("paid"));
    let second = run.call(Operand::Function(FunctionId(1)), &[]);
    let found = run.emit(Instruction::Load(status(&second), rows::raw()));
    run.give(found);
    let mut make = Body::new("make", &[], &[]);
    let object = make.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![] }));
    make.give(object);

    assert!(returned(&Program::new(vec![run, make])).has(&Constant::Absent));
}

#[test]
fn write_through_a_register_changes_the_register() {
    let mut run = Body::new("run", &[], &[]);
    let list = run.compute(rows::list(), &[]);
    run.store(through(&list).with(Link::Append), text("paid"));
    let item = run.emit(Instruction::Load(through(&list).with(Link::Index(Operand::int(0))), rows::raw()));
    run.give(item);

    assert_eq!(content(run), Content::atom(Atom::Constant(Constant::text("paid"))));
}

#[test]
fn write_through_an_object_does_not_put_it_back() {
    let field = || through(&Operand::Slot(0)).with(Link::Field(text("status")));
    let mut run = Body::new("run", &["this", "status"], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields: vec![("status".into(), Operand::NULL)] }));
    run.store(Place::slot(0), object.clone());
    run.store(field(), object);
    let cell = run.emit(Instruction::Refer(field()));
    run.emit(Instruction::Bind(Place::slot(1), cell));
    run.store(Place::slot(1).with(Link::Field(text("status"))), text("paid"));
    let status = run.emit(Instruction::Load(field(), rows::raw()));
    run.give(status);

    assert_eq!(content(run), Content::atom(Atom::Constant(Constant::text("paid"))));
}

#[test]
fn write_to_a_global_goes_through_the_cell_that_it_holds() {
    let global = || Place::from(Base::Global("counter".into()));
    let mut run = Body::new("run", &["value"], &[]);
    let cell = run.emit(Instruction::Refer(Place::slot(0)));
    run.emit(Instruction::Bind(global(), cell));
    run.store(global(), text("paid"));
    run.give(Operand::Slot(0));

    assert_eq!(content(run), Content::atom(Atom::Constant(Constant::text("paid"))));
}
