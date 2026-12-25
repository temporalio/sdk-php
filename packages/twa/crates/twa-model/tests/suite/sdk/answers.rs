use std::collections::BTreeSet;
use std::path::Path;
use std::sync::LazyLock;
use twa_model::sdk;
use twa_php::declaration::Visibility;
use twa_php::index::Index;

const SDK: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../../..");
const ANSWERS: &str = include_str!("../../sdk/answers.txt");
const TESTS: [&str; 3] = ["Temporal\\Api\\Testservice\\", "Temporal\\Tests\\", "Temporal\\Testing\\"];
const CONTEXTS: [&str; 2] = ["Temporal\\Workflow\\WorkflowContextInterface::", "Temporal\\Workflow\\ScopedContextInterface::"];

static METHODS: LazyLock<BTreeSet<String>> = LazyLock::new(|| {
    let index = Index::open(Path::new(SDK), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let is_public = |name: &str| name.starts_with("Temporal\\") && !TESTS.iter().any(|tests| name.starts_with(tests));
    let classes = index.project_classes().into_iter().filter(|name| is_public(name));
    let methods = classes.filter_map(|name| index.class(&name).ok()).flat_map(|class| {
        let own = class.methods.values().filter(|method| method.flags.visibility == Visibility::Public && method.declared_in == *class.name());

        own.map(|method| name(class.name(), &method.name)).collect::<Vec<_>>()
    });

    methods.collect()
});

fn name(class: &str, method: &str) -> String {
    format!("{class}::{method}")
}

fn listed() -> impl Iterator<Item = &'static str> {
    ANSWERS.lines().map(|line| line.split(' ').nth(1).unwrap())
}

fn covers(listed: &str, method: &str) -> bool {
    listed.strip_suffix('*').map_or(listed == method, |start| method.starts_with(start))
}

fn has_row(method: &str) -> bool {
    let of_the_facade = CONTEXTS.iter().find_map(|context| method.strip_prefix(context)).map(|own| name("Temporal\\Workflow", own));

    sdk::method(of_the_facade.as_deref().unwrap_or(method)).is_some()
}

#[test]
fn each_method_of_the_sdk_has_an_answer() {
    let missing: Vec<_> = METHODS.iter().filter(|method| !has_row(method) && !listed().any(|listed| covers(listed, method))).collect();

    assert_eq!(missing, Vec::<&String>::new());
}

#[test]
fn each_answer_names_a_method_of_the_sdk() {
    let old: Vec<_> = listed().filter(|listed| !METHODS.iter().any(|method| covers(listed, method))).collect();

    assert_eq!(old, Vec::<&str>::new());
}

#[test]
fn each_row_names_a_method_of_the_sdk() {
    let is_own = |name: &&str| name.starts_with("Temporal\\");
    let old: Vec<_> = sdk::methods().map(|method| method.name).filter(is_own).filter(|name| !METHODS.contains(*name)).collect();

    assert_eq!(old, Vec::<&str>::new());
}

#[test]
fn no_method_has_a_row_and_an_answer() {
    let twice: Vec<_> = listed().filter(|listed| has_row(listed)).collect();

    assert_eq!(twice, Vec::<&str>::new());
}
