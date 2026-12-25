use crate::program::{Body, Program, field, text};
use twa_ir::graph::{Creation, Instruction, Key, Link, Nothing, Operand, Place, Site, Step};
use twa_ir::values::{Cell, Engine, Observer, Owner, Reached, Spot, View};

#[derive(Default)]
struct Stores(Vec<Vec<Reached>>);

impl Observer for Stores {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, view: &dyn View) {
        if let Instruction::Store(place, _) = &step.instruction {
            self.0.push(view.cells(place));
        }
    }
}

fn stores(place: Place<Nothing>) -> Vec<Vec<Reached>> {
    let mut run = Body::new("run", &["own"], &[]);
    let object = run.emit(Instruction::New(Creation::Object { class: "Own".into(), fields: vec![("list".into(), Operand::NULL)] }));
    run.store(Place::slot(0), object);
    run.store(place, Operand::int(1));
    let program = Program::new(vec![run]);

    Engine::new(&program, &[program.entry()]).ask(Stores::default()).0
}

fn list(site: Site) -> Cell {
    Cell { owner: Owner::Object(site), key: Some(Key::Text(b"list".as_slice().into())) }
}

fn first(program: &[Vec<Reached>]) -> Site {
    let Owner::Object(site) = program[1][0].cells.first().unwrap().owner else { panic!("an object of the program") };

    site
}

#[test]
fn a_store_into_a_variable_reaches_no_cell() {
    assert_eq!(stores(field(0, "list"))[0], []);
}

#[test]
fn a_store_into_a_field_reaches_the_whole_field() {
    let stores = stores(field(0, "list"));

    assert_eq!(stores[1], [Reached { cells: [list(first(&stores))].into(), is_certain: true, is_whole: true }]);
}

#[test]
fn a_store_into_an_item_reaches_a_part_of_the_field() {
    let stores = stores(field(0, "list").with(Link::Index(text("one"))));

    assert_eq!(stores[1], [Reached { cells: [list(first(&stores))].into(), is_certain: true, is_whole: false }]);
}
