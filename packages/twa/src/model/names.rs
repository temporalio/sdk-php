use crate::checks::{self};
use crate::error::Error;
use crate::project::short_name;
use crate::rules::Rule;
use crate::runtime;
use crate::tla;
use indexmap::IndexMap;
use std::collections::HashSet;

const STANDARD_NAMES: [&str; 32] = [
    "state",
    "batch",
    "Null",
    "Opaque",
    "Uninitialized",
    "Int",
    "Nat",
    "Seq",
    "Len",
    "Append",
    "Head",
    "Tail",
    "SubSeq",
    "SelectSeq",
    "IsFiniteSet",
    "Cardinality",
    "Print",
    "PrintT",
    "Assert",
    "JavaTime",
    "TLCGet",
    "TLCSet",
    "Permutations",
    "SortSeq",
    "ToString",
    "RandomElement",
    "Any",
    "TLCEval",
    "BOOLEAN",
    "STRING",
    "TRUE",
    "FALSE",
];
const RESERVED_MODULE_NAMES: &str = "Bags FiniteSets Integers Naturals Randomization Reals Sequences TLC TLCExt Values PhpValues Choices Server WorkflowRuntime MergedRuntime \
    BOOLEAN STRING TRUE FALSE Closes PlainStart BeforeTheBound BeforeTheLastMessage NoErrorIsAssumed Started_Cover conform";

pub(crate) fn module_name(class: &str) -> String {
    let name = tla::identifier(short_name(class));
    if checks::is_reserved(&name) || RESERVED_MODULE_NAMES.split_whitespace().chain(tla::KEYWORDS.split_whitespace()).any(|reserved| reserved == name) {
        return format!("{name}Workflow");
    }

    name
}

pub(crate) fn name_in_use(name: &str, owner: &str) -> Error {
    Error::Project(format!("The rule name {name} is already in use, because {owner}. Give the rule another name."))
}

pub(crate) fn owner(name: &str) -> &'static str {
    if tla::KEYWORDS.split_whitespace().any(|keyword| keyword == name) {
        "it is a keyword of TLA+"
    } else if !STANDARD_NAMES.contains(&name) && defined_names(&[runtime::VALUES]).contains(name) {
        "the module Values of the model defines it"
    } else if !STANDARD_NAMES.contains(&name) && defined_names(&[runtime::PHP_VALUES]).contains(name) {
        "the module PhpValues of the model defines it"
    } else {
        "the model defines it"
    }
}

pub(crate) fn rule_of<'a>(name: &'a str, rules: &IndexMap<String, Rule>) -> Option<&'a str> {
    ["Applies", "Reaches"].iter().find_map(|suffix| name.strip_suffix(suffix).filter(|base| rules.contains_key(*base)))
}

pub(crate) fn standard_in_use<'a>(
    rules: impl IntoIterator<Item = &'a String>,
    checks: impl Iterator<Item = (&'a String, &'a String)> + Clone,
) -> Option<Error> {
    rules.into_iter().find_map(|rule| {
        let check = checks.clone().find(|(name, definition)| *name == rule || *definition == rule)?;
        Some(name_in_use(rule, &format!("the standard check {} defines it", check.0)))
    })
}

pub(super) fn defined_names(texts: &[&str]) -> HashSet<String> {
    let mut names: HashSet<String> = STANDARD_NAMES.into_iter().chain(tla::KEYWORDS.split_whitespace()).map(String::from).collect();
    for line in texts.iter().flat_map(|text| text.lines()) {
        let name = line.split(|symbol: char| !symbol.is_ascii_alphanumeric() && symbol != '_').next().unwrap_or_default();
        let rest = line[name.len()..].trim_start();
        if !name.is_empty() && (rest.starts_with("==") || rest.starts_with('(')) {
            names.insert(name.to_string());
        }
    }

    names
}
