use crate::checker::{Model as Files, status};
use std::fs;
use std::path::Path;
use twa_ir::graph::{Instruction, Nothing, Step};
use twa_ir::values::{Engine, Entry, Observer, Spot, View};
use twa_model::library::Library;
use twa_model::model::{Limits, Model};
use twa_model::sdk::{self, Operation};
use twa_model::workflow::Workflow;
use twa_php::bind::{Bind, Made};
use twa_php::index::Index;

const WORLD: [(&str, &str); 2] = [("Results(name)", "{\"done\"}"), ("Errors(name, limits)", "{}")];
const GREETINGS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/php/greetings/src");
const SDK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../..");
const PACKAGES: [(&str, &str, &str); 5] = [
    ("temporal/sdk", r"Temporal\\", "src"),
    ("react/promise", r"React\\Promise\\", "vendor/internal/promise/src"),
    ("nesbot/carbon", r"Carbon\\", "vendor/nesbot/carbon/src/Carbon"),
    ("psr/log", r"Psr\\Log\\", "vendor/psr/log/src"),
    ("ramsey/uuid", r"Ramsey\\Uuid\\", "vendor/ramsey/uuid/src"),
];
const ENDS: &str = "{\"completed\", \"failed\", \"continued\", \"stuck\"}";

pub fn index(name: &str, body: &str) -> Index {
    with_flow(name, &include_str!("../../php/greetings/Flow.php").replacen("BODY;", body, 1))
}

pub fn with_flow(name: &str, flow: &str) -> Index {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("php-{name}"));
    let manifest = format!(r#"{{"autoload": {{"psr-4": {{"Greetings\\\\Flow\\\\": "src", "Greetings\\\\": "{GREETINGS}"}}}}}}"#);
    let packages = PACKAGES
        .map(|(name, namespace, source)| format!(r#"{{"name": "{name}", "install-path": "{SDK}", "autoload": {{"psr-4": {{"{namespace}": "{source}"}}}}}}"#));
    fs::create_dir_all(folder.join("src")).unwrap();
    fs::create_dir_all(folder.join("vendor/composer")).unwrap();
    fs::write(folder.join("composer.json"), manifest).unwrap();
    fs::write(folder.join("vendor/composer/installed.json"), format!(r#"{{"packages": [{}]}}"#, packages.join(", "))).unwrap();
    fs::write(folder.join("src/Flow.php"), flow).unwrap();

    Index::open(&folder, vec![]).unwrap_or_else(|error| panic!("{error}"))
}

pub fn with_package(name: &str, flow: &str, library: &str) -> Index {
    with_flow(name, flow);
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("php-{name}"));
    let list = folder.join("vendor/composer/installed.json");
    let own = r#"{"packages": [{"name": "own/own", "install-path": "../own", "autoload": {"classmap": ["Own.php"]}}, "#;
    fs::create_dir_all(folder.join("vendor/own")).unwrap();
    fs::write(folder.join("vendor/own/Own.php"), format!("<?php namespace Own; {library}")).unwrap();
    fs::write(&list, fs::read_to_string(&list).unwrap().replacen(r#"{"packages": ["#, own, 1)).unwrap();

    Index::open(&folder, vec![]).unwrap_or_else(|error| panic!("{error}"))
}

#[derive(Default)]
struct Started(Vec<Operation>);

impl Observer for Started {
    fn step(&mut self, _: Spot, step: &Step<Nothing>, view: &dyn View) {
        let Instruction::Compute(row, operands) = &step.instruction else { return };
        let Some(operation) = sdk::method(&row.name).and_then(|method| method.operation) else { return };

        self.0.push(operation(&operands.iter().map(|operand| view.value(operand).content).collect::<Vec<_>>()));
    }
}

fn workflow(index: &Index) -> Workflow {
    Workflow::of(index, "Greetings\\Flow\\Flow").unwrap_or_else(|missing| panic!("{missing}")).expect("a workflow")
}

pub fn operation(name: &str, body: &str) -> Operation {
    let index = index(name, body);
    let bind = Bind::new(&index, &Library);
    let method = workflow(&index).start;
    let function = bind.add(Made::Scoped { function: method.function, scope: method.scope.clone(), called: method.declared_in.clone(), given: None });
    let start = Entry { function, receiver: None, arguments: vec![] };

    Engine::new(&bind, &[start]).ask(Started::default()).0.remove(0)
}

pub fn program(index: &Index) -> String {
    let text = Model::of(index, &workflow(index), Limits { operations: 8, batch: 1, messages: 0 }).text;
    let text = text.replacen("OwnState == ", "OwnState == [rejected |-> \"\"] @@ ", 1);

    WORLD.iter().fold(text, |text, (name, value)| {
        let (before, after) = text.split_once(&format!("\n{name} == ")).unwrap_or_else(|| panic!("{name} is not in {text}"));
        let (_, after) = after.split_once("\n\n").expect("an end of a definition");

        format!("{before}\n{name} == {value}\n\n{after}")
    })
}

pub fn assert_at_the_end(name: &str, body: &str, expression: &str, value: &str) {
    let ends = format!("IF state.status \\in {ENDS} THEN {{0}} ELSE {{}}");

    assert_each(name, body, &ends, expression, value);
}

pub fn assert_sent(name: &str, body: &str, command: &str, expression: &str, value: &str) {
    let sent = format!(
        "{{sent \\in UNION {{{{state.commands[i][j] : j \\in DOMAIN state.commands[i]}} : i \\in DOMAIN state.commands}} : sent.command = \"{command}\"}}"
    );

    assert_each(name, body, &sent, expression, value);
}

fn assert_each(name: &str, body: &str, all: &str, expression: &str, value: &str) {
    let claims = format!(
        "Sent == {all}\n\nClaim == \\A sent \\in Sent : ({expression}) = {value} \\/ Assert(FALSE, ToString({expression}))\n\nNothingIsFound == Sent = {{}}\n\n"
    );
    let text = program(&index(name, body)).replacen("\n====\n", &format!("\n{claims}====\n"), 1);
    let model = Files::of(&format!("sdk-{name}"), &text);
    let (reached, claimed) = (model.report("NothingIsFound"), model.report("Claim"));

    assert_eq!(status(&reached), "invariant", "{text}{reached}");
    assert_eq!(status(&claimed), "ok", "{text}{claimed}");
}
