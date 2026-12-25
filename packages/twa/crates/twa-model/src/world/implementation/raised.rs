use super::observed::{Observed, Raise};
use super::{Final, Thrown};
use std::collections::BTreeSet;
use twa_ir::graph::{Constant, Name};
use twa_ir::value::{Atom, Classes, Content, Source, Value};
use twa_ir::values::{Engine, Entry};
use twa_php::bind::{Bind, content};
use twa_php::declaration::Type;
use twa_php::index::class::Method;

pub const APPLICATION_FAILURE: &str = "Temporal\\Exception\\Failure\\ApplicationFailure";
const VISITS: u64 = 1_500;
const FINAL_FAILURES: [&str; 2] = ["Temporal\\Exception\\Failure\\TerminatedFailure", "Temporal\\Exception\\Failure\\TimeoutFailure"];

pub fn raised(bind: &Bind, class: &Name, method: &Method) -> Thrown {
    let hints = method.signature.parameters.iter().map(|parameter| content(parameter.hint.as_ref().map(|hint| method.scope.hint(hint)).as_ref()));
    let receiver = (!method.flags.is_static).then(|| content(Some(&Type::Class(class.clone()))));
    let mut engine = Engine::within(VISITS, bind, &[Entry { function: method.function, receiver, arguments: hints.collect() }]);
    let observed = engine.ask(Observed::default());
    let mut reading = Reading { classes: bind, observed: &observed, is_thrown: false, unknown: observed.completes_elsewhere(), types: BTreeSet::new() };
    if let Some(raised) = engine.raised(method.function) {
        reading.read(&raised, &engine.links().all_before_each(&raised.origins));
    }

    reading.thrown()
}

struct Reading<'r> {
    classes: &'r dyn Classes,
    observed: &'r Observed,
    is_thrown: bool,
    unknown: Option<String>,
    types: BTreeSet<String>,
}

impl Reading<'_> {
    fn read(&mut self, raised: &Value, sources: &BTreeSet<Source>) {
        for atom in raised.content.atoms() {
            if let Atom::Object(site, class) = atom {
                let (kind, is_final) = self.observed.fields.get(site).cloned().unwrap_or_default();
                self.created(class, &kind, &is_final, &self.observed.place(*site));
            }
        }
        for source in sources {
            let Source::Step(site) = source else { continue };
            match self.observed.raises.get(site) {
                Some(Raise::Created(class, kind, is_final)) => self.created(class, kind, is_final, &self.observed.place(*site)),
                Some(Raise::Unread(content)) if self.can_be_final(content) => {
                    self.unknown = Some(format!("the tool does not read {}", self.observed.place(*site)));
                }
                _ => {}
            }
        }
    }

    fn created(&mut self, class: &str, kind: &Content, is_final: &Content, place: &str) {
        self.is_thrown |= FINAL_FAILURES.contains(&class);
        if !self.classes.is_a(class, APPLICATION_FAILURE) {
            self.types.insert(class.into());

            return;
        }
        match is_final.single() {
            Some(Atom::Constant(Constant::Bool(is_final))) => self.is_thrown |= is_final,
            _ => self.unknown = Some(format!("the tool does not know nonRetryable of {place}")),
        }
        if let Some(Atom::Constant(Constant::Text(kind))) = kind.single() {
            self.types.insert(String::from_utf8_lossy(kind).into());
        }
    }

    fn can_be_final(&self, content: &Content) -> bool {
        let is_related = |class: &Name| self.classes.is_a(APPLICATION_FAILURE, class) || self.classes.is_a(class, APPLICATION_FAILURE);

        content.classes().is_empty() || content.classes().iter().any(is_related)
    }

    fn thrown(self) -> Thrown {
        let is_final = match self.unknown {
            _ if self.is_thrown => Final::Thrown,
            Some(reason) => Final::Unknown(reason),
            None => Final::Never,
        };

        Thrown { is_final, types: self.types }
    }
}
