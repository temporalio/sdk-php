use crate::names::Returned;
use crate::program::{Body, Program, field, text};
use crate::rows;
use twa_ir::graph::{Constant, Creation, End, FunctionId, Instruction, Link, Name, Nothing, Operand, Place, Site};
use twa_ir::value::{Atom, Content};
use twa_ir::values::{Engine, Entry};

const STATUS: &str = "status";

fn seen_by_a_handler(fields: Vec<(Name, Operand)>, main: impl Fn(&mut Body<Nothing>, Operand)) -> Content {
    let site = Site { function: FunctionId(0), block: 0, step: 0, part: 0 };
    let mut run = Body::new("run", &[], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "A".into(), fields }));
    main(&mut run, object);
    run.give(Operand::NULL);
    let mut handler = Body::new("handler", &["this"], &[]);
    let status = handler.load(field(0, STATUS));
    let next = handler.block();
    handler.end(End::Jump(next));
    handler.start(next);
    handler.store(field(0, STATUS), text("late"));
    handler.give(status);
    let program = Program::new(vec![run, handler]);
    let object = Content::atom(Atom::Object(site, "A".into()));
    let handler = Entry { function: FunctionId(1), receiver: Some(object), arguments: vec![], is_apart: false };
    let main = Entry { function: FunctionId(0), receiver: None, arguments: vec![], is_apart: false };
    let seen = |entries: [Entry; 2]| Engine::new(&program, &entries).ask(Returned::default()).0.remove(&FunctionId(1)).unwrap_or_default();
    let first = seen([main.clone(), handler.clone()]);
    assert_eq!(first, seen([handler, main]));

    first
}

fn statuses<const N: usize>(all: [&str; N]) -> Content {
    Content::atoms_of(all.map(|status| Atom::Constant(Constant::text(status))))
}

fn open() -> Vec<(Name, Operand)> {
    vec![(STATUS.into(), text("open"))]
}

#[test]
fn handler_does_not_see_an_object_before_its_creation() {
    assert_eq!(seen_by_a_handler(open(), |_, _| {}), statuses(["late", "open"]));
}

#[test]
fn handler_does_not_see_the_value_before_the_object_is_given_away() {
    let content = seen_by_a_handler(open(), |run, object| {
        run.store(Place::value(object.clone()).with(Link::Field(text(STATUS))), text("paid"));
        run.compute(rows::peek(), &[object]);
    });

    assert_eq!(content, statuses(["late", "paid"]));
}

#[test]
fn handler_reads_null_from_a_field_that_no_step_wrote() {
    let content = seen_by_a_handler(vec![], |_, _| {});

    assert!(content.has(&Constant::Null));
    assert!(content.has(&Constant::text("late")));
}
