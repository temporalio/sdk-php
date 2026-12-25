use super::Entry;
use super::body::Body;
use super::frame::Frame;
use super::last::method;
use super::model::Model;
use super::names::{self, Variable};
use super::sources::Sources;
use super::tree::Tree;
use crate::sdk::Method;
use crate::table::fill;
use std::collections::BTreeSet;
use twa_ir::graph::{BlockId, Creation, Instruction, Name, Slot};

impl Body {
    pub fn creation(&self, given: &[String]) -> String {
        let name = format!("New_{}", self.name);
        let absent = std::iter::repeat_n("Null".into(), self.given().len().saturating_sub(given.len()));
        let given: Vec<_> = given.iter().cloned().chain(absent).collect();

        if given.is_empty() { name } else { format!("{name}({})", given.join(", ")) }
    }

    fn constructor(&self, sources: &Sources) -> String {
        let given = self.given();
        let parameters: Vec<_> = (1..=given.len()).map(|position| format!("p{position}")).collect();
        let head = if parameters.is_empty() { format!("New_{}", self.name) } else { format!("New_{}({})", self.name, parameters.join(", ")) };
        let variables = self.variables.iter().map(|variable| {
            let position = given.iter().position(|slot| Variable::Slot(*slot) == *variable);
            let value = position.map_or("Null", |position| &parameters[position]);

            format!("{} |-> {value}", self.variable_name(*variable))
        });
        let variables: Vec<_> = variables.collect();
        let variables = if variables.is_empty() { "<<>>".into() } else { format!("[{}]", variables.join(", ")) };

        let places: Vec<_> = self.guesses().into_iter().enumerate().map(|(index, (_, line))| self.place(index + 1, sources.text(line))).collect();
        let guesses = if self.is_condition && !places.is_empty() { format!(", guesses |-> <<{}>>", places.join(", ")) } else { String::new() };

        format!("{head} == [pc |-> \"{}\", up |-> 0, vars |-> {variables}{guesses}]\n\n", self.block_name(0))
    }

    fn parameter_name(&self, slot: Slot) -> String {
        let variable = Variable::Slot(slot);
        let name = if self.variables.contains(&variable) { self.variable_name(variable) } else { String::new() };

        names::text(name.as_bytes())
    }

    fn place(&self, index: usize, place: &str) -> String {
        let place = format!("[place |-> {}]", names::text(place.as_bytes()));

        format!("[name |-> \"{}_{index}\", shared |-> FALSE, lasts |-> FALSE, place |-> {place}]", self.name)
    }
}

impl Model<'_> {
    pub fn text(&self, entries: &[Entry]) -> String {
        let forms = &self.forms;
        let mut text = self.public_fields();
        text.push_str(&format!(
            "FieldOf(s, value, field) == IF Has(value, \"object\") \\/ Has(value, \"class\") THEN KnownField(s, value, OwnField(field)) ELSE {}\n\n",
            fill(forms.places.read_field, "s", &["value", "field"]),
        ));
        text.push_str(&self.parameters());
        text.push_str(&self.own_state());
        text.push_str(&format!("Encoded(s, values) == [i \\in DOMAIN values |-> {}]\n\n", fill(forms.payload, "s", &["values[i]"])));
        self.bodies.values().for_each(|body| text.push_str(&body.constructor(&self.sources)));
        let conditions: Vec<_> = self.bodies.values().filter(|body| body.is_condition).collect();
        for body in &conditions {
            let leaders: Vec<_> = body.layout.leaders().map(|leader| format!("{}(_, _, _)", body.block_name(leader))).collect();
            text.push_str(&format!("RECURSIVE {}\n", leaders.join(", ")));
        }
        for body in &conditions {
            for leader in body.layout.leaders() {
                text.push_str(&format!("{}(s, v, given) ==\n    {}\n\n", body.block_name(leader), self.block(body, leader).text(4)));
            }
        }
        let mut blocks = vec![];
        for body in self.bodies.values().filter(|body| !body.is_condition) {
            for leader in body.layout.leaders() {
                let name = body.block_name(leader);
                text.push_str(&format!("{name}(s, c) ==\n    {}\n\n", self.block(body, leader).text(4)));
                blocks.push(name);
            }
        }
        text.push_str(&program(&blocks));
        text.push_str(&self.condition(&conditions));
        text.push_str(&self.handler(entries));

        text
    }

    fn parameters(&self) -> String {
        let cases = self.bodies.values().filter(|body| !body.routine.parameters.is_empty()).map(|body| {
            let names: Vec<_> = body.routine.parameters.iter().map(|parameter| body.parameter_name(parameter.slot)).collect();

            format!("closure.pc = \"{}\" -> <<{}>>\n      [] ", body.block_name(0), names.join(", "))
        });

        format!("Parameters(closure) ==\n    CASE ~Has(closure, \"pc\") -> <<>>\n      [] {}OTHER -> <<>>\n\n", cases.collect::<String>())
    }

    fn methods(&self) -> impl Iterator<Item = &'static Method> {
        let steps = self.bodies.values().flat_map(|body| &body.routine.blocks).flat_map(|block| &block.steps);

        steps.filter_map(method)
    }

    fn own_state(&self) -> String {
        let fields: BTreeSet<_> = self.methods().filter_map(|method| method.state).collect();
        let fields: String = fields.into_iter().map(|(name, start)| format!(" @@ (\"{name}\" :> {start})")).collect();

        format!("OwnState == <<>>{fields}\n\n")
    }

    fn condition(&self, conditions: &[&Body]) -> String {
        let of_objects: BTreeSet<_> = self.methods().filter_map(|method| method.condition).collect();
        let of_objects = of_objects.into_iter().map(|condition| format!("~Has(closure, \"pc\") -> {condition}(s, closure)\n      [] "));
        let of_closures = conditions.iter().map(|body| {
            let name = body.block_name(0);

            format!("closure.pc = \"{name}\" -> Outcome(closure, {name}(s, closure.vars, Given(closure)))\n      [] ")
        });

        format!("Condition(s, closure) ==\n    CASE {}OTHER -> FALSE\n\n", of_objects.chain(of_closures).collect::<String>())
    }

    fn public_fields(&self) -> String {
        let steps = self.bodies.values().flat_map(|body| &body.routine.blocks).flat_map(|block| &block.steps);
        let classes: BTreeSet<_> = steps
            .filter_map(|step| match &step.instruction {
                Instruction::New(Creation::Object { class, .. }) => Some(class),
                _ => None,
            })
            .collect();
        let quoted = |name: &Name| names::text(name.as_bytes());
        let fields = classes.into_iter().map(|class| {
            let fields: Vec<_> = self.table.public_fields(class).iter().map(quoted).collect();

            format!(" @@ ({} :> <<{}>>)", quoted(class), fields.join(", "))
        });

        format!("PublicFields == <<>>{}\n\n", fields.collect::<String>())
    }

    fn block(&self, body: &Body, leader: BlockId) -> Tree {
        let mut frame = Frame::new(self, body);
        if !body.variables.is_empty() && !body.is_condition {
            frame.names.push(("v".into(), "s.scopes[c].vars".into()));
        }
        if leader == 0 {
            for slot in body.new_cells() {
                let value = frame.raw(Variable::Slot(slot));
                frame.renew(slot, &value);
            }
        }

        frame.tree(leader)
    }

    fn handler(&self, entries: &[Entry]) -> String {
        let cases = entries.iter().map(|entry| {
            let body = &self.bodies[&entry.context];
            let is_given = |slot: &Slot| !body.constants.contains_key(slot);
            let given = names::given(&body.routine).into_iter().zip(&entry.arguments).filter(|(slot, _)| is_given(slot));
            let creation = body.creation(&given.map(|(_, argument)| argument.clone()).collect::<Vec<_>>());
            let condition = if entry.condition.is_empty() { String::new() } else { format!(" /\\ {}", entry.condition) };

            format!("kind = \"{}\"{condition} -> {creation}\n      [] ", entry.kind)
        });

        format!("Handler(kind, message) ==\n    CASE {}OTHER -> [pc |-> \"\", up |-> 0, vars |-> <<>>]\n\n", cases.collect::<String>())
    }
}

fn program(blocks: &[String]) -> String {
    let cases: Vec<_> = blocks.iter().map(|name| format!("pc = \"{name}\" -> {name}(s, c)")).collect();

    format!("Program(s, c) ==\n    LET pc == s.scopes[c].pc IN\n    CASE {}\n\n", cases.join("\n      [] "))
}
