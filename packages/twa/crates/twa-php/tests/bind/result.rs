use crate::project::{Project, php};
use std::collections::BTreeSet;
use twa_ir::effect::Effect;
use twa_ir::graph::{Constant, End, Instruction, Nothing, Operand, Reach, Row, Step};
use twa_ir::value::{Atom, Content};
use twa_ir::values::{Engine, Entry, Observer, Spot, View};
use twa_php::bind::{Bind, Library, Request, Steps};
use twa_php::index::class::Class;
use twa_php::index::package::Package;
use twa_php::language::Types;

pub struct NoLibrary;

impl Library for NoLibrary {
    fn owner<'c>(&self, _: &'c Class, _: &str) -> Option<&'c Class> {
        None
    }

    fn reads(&self, package: &Package) -> bool {
        &*package.name == "acme/read"
    }

    fn has_function(&self, _: &str) -> bool {
        false
    }

    fn call(&self, _: &Request<'_>, steps: &mut Steps<'_>) -> Operand {
        steps.unknown("Library", "no library", Reach::Frame)
    }

    fn effect(&self, _: &Row, _: &[Content]) -> Option<Effect> {
        None
    }

    fn is_apart(&self, _: &Row) -> bool {
        false
    }

    fn is_stub(&self, _: &str) -> bool {
        false
    }
}

struct Returned {
    function: twa_ir::graph::FunctionId,
    content: Content,
    reasons: BTreeSet<String>,
}

impl Observer for Returned {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, _: &dyn View) {
        if let Instruction::Unknown { reason, .. } = &step.instruction {
            self.reasons.insert(reason.to_string());
        }
    }

    fn end(&mut self, _: Spot, end: &End, view: &dyn View) {
        if let End::Return(value) = end
            && view.context().function == self.function
        {
            self.content.join(&view.value(value).content, &mut vec![]);
        }
    }
}

pub fn of_project(project: &Project) -> String {
    let bind = Bind::new(project, &NoLibrary);
    let function = project.function("f").unwrap();
    let mut engine = Engine::new(&bind, &[Entry { function, receiver: None, arguments: vec![], is_apart: false }]);
    let returned = engine.ask(Returned { function, content: Content::default(), reasons: BTreeSet::new() });
    let reasons: Vec<_> = returned.reasons.into_iter().map(|reason| format!("unknown: {reason}")).collect();
    let parts: Vec<_> = parts(&returned.content).into_iter().chain(reasons).collect();

    parts.join(", ")
}

pub fn of(text: &str) -> String {
    of_project(&php(text))
}

fn parts(content: &Content) -> Vec<String> {
    let mut all: Vec<_> = content.atoms().iter().map(atom).collect();
    all.extend(content.classes().iter().map(|class| format!("a {class}")));
    let kinds = Content::any_of(content.kinds());
    let names =
        [(Types::INT, "int"), (Types::FLOAT, "float"), (Types::TEXT, "text"), (Types::ARRAY, "array"), (Types::OBJECT, "object"), (Types::CLOSURE, "closure")];
    all.extend(names.into_iter().filter(|(own, _)| Types::of(&kinds).has(*own)).map(|(_, name)| name.to_string()));
    if let Some(shape) = content.array() {
        let items: Vec<_> = shape.values().map(|value| parts(&value.content).join("|")).collect();
        all.push(format!("[{}]", items.join(", ")));
    }

    all
}

fn atom(atom: &Atom) -> String {
    match atom {
        Atom::Constant(Constant::Text(text)) => format!("'{}'", String::from_utf8_lossy(text)),
        Atom::Constant(constant) => constant.to_string(),
        Atom::Object(_, class) => format!("new {class}"),
        Atom::Function(_) | Atom::Closure(..) | Atom::Method(..) => "callable".into(),
        Atom::Coroutine(_) => "generator".into(),
        Atom::Cell(_) => "cell".into(),
    }
}
