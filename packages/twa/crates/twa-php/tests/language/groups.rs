use std::collections::{HashMap, HashSet};
use twa_php::language::{self, FAMILY, GROUPS, Group, Rows, constant_class, constants, function, function_class, function_names};

type Names = HashMap<&'static str, &'static str>;

type Kind = (fn(&'static Group) -> &'static Rows, fn() -> Names);

const KINDS: [Kind; 2] = [(|group| &group.functions, functions), (|group| &group.constants, all_constants)];
const NOTHING: Vec<String> = vec![];

fn functions() -> Names {
    function_names().collect()
}

fn all_constants() -> Names {
    constants().iter().map(|(name, constant)| (*name, constant.extension)).collect()
}

fn faults(test: fn(&'static Group, &'static str, &Names) -> bool) -> Vec<String> {
    let mut faults = vec![];
    for (rows, names) in KINDS {
        let names = names();
        for group in GROUPS {
            faults.extend(rows(group).all().filter(|(name, _)| test(group, name, &names)).map(|(name, _)| name.to_owned()));
        }
    }

    faults
}

#[test]
fn each_function_and_method_has_a_class() {
    let has_facts = |name: &str| function(name).is_some_and(|function| function.has_facts());
    let mut open: Vec<_> = function_names().map(|(name, _)| name).filter(|name| !has_facts(name) && function_class(name).is_none()).collect();
    open.sort_unstable();

    assert!(function_names().count() > 9000);
    assert_eq!(open, Vec::<&str>::new());
}

#[test]
fn each_constant_has_a_class() {
    let mut open: Vec<_> = constants().keys().filter(|name| constant_class(name).is_none()).collect();
    open.sort_unstable();

    assert!(constants().len() > 14000);
    assert_eq!(open, Vec::<&&str>::new());
}

#[test]
fn each_function_of_a_library_has_facts() {
    let open: Vec<_> =
        language::all().filter(|function| !function.has_facts() && function_class(function.name()).is_none()).map(|function| function.name()).collect();

    assert_eq!(open, Vec::<&str>::new());
}

#[test]
fn each_name_in_a_group_is_a_name_of_its_extensions() {
    let faults = faults(|group, name, names| match name.strip_suffix(FAMILY) {
        Some(start) => !names.iter().any(|(name, extension)| name.starts_with(start) && group.extensions.contains(extension)),
        None => !names.get(name).is_some_and(|extension| group.extensions.contains(extension)),
    });

    assert_eq!(faults, NOTHING);
}

#[test]
fn no_name_is_in_two_rows() {
    let mut twice = vec![];
    for (rows, _) in KINDS {
        let mut names = HashSet::new();
        twice.extend(GROUPS.iter().flat_map(|group| rows(group).all()).filter(|(name, _)| !names.insert(*name)).map(|(name, _)| name.to_owned()));
    }

    assert_eq!(twice, NOTHING);
}

#[test]
fn no_extension_has_two_defaults() {
    let mut twice = vec![];
    for (rows, _) in KINDS {
        let mut extensions = HashSet::new();
        let with_default = GROUPS.iter().filter(|group| rows(group).other.is_some());
        twice.extend(
            with_default.flat_map(|group| group.extensions).filter(|extension| !extensions.insert(**extension)).map(|extension| (*extension).to_owned()),
        );
    }

    assert_eq!(twice, NOTHING);
}

#[test]
fn no_name_has_facts_and_a_row() {
    let twice = faults(|_, name, _| function(name).is_some_and(|function| function.has_facts()));

    assert_eq!(twice, NOTHING);
}
