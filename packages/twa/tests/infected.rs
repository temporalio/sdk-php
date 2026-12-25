use std::collections::BTreeMap;
use twa::php::Project;
use twa::temporal::BORDERS;
use twa::temporal::infected::{Kind, covers, infection, rows};

fn prelude() -> Project {
    Project::read(vec![], BORDERS).expect("the built-in functions")
}

fn functions(project: &Project) -> Vec<&str> {
    let functions = project.graph.functions().iter();
    functions.map(|function| function.name.as_str()).collect()
}

fn clean_with(function: &str) -> Option<u32> {
    infection(function)
        .expect("an infected function")
        .1
        .clean_with
}

#[test]
fn each_name_is_a_built_in_function() {
    let project = prelude();
    let functions = functions(&project);
    let names = rows().flat_map(|(_, row)| row.names().chain(row.exceptions()));
    let is_absent = |name: &&str| !functions.iter().any(|function| covers(name, function));
    assert_eq!(names.filter(is_absent).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn each_exception_is_in_its_group() {
    let is_outside = |exception: &str, names: Vec<&str>| {
        !names
            .iter()
            .any(|name| *name != exception && covers(name, exception))
    };
    let outside = rows().flat_map(|(_, row)| {
        let exceptions = row.exceptions();
        exceptions.filter(move |exception| is_outside(exception, row.names().collect()))
    });
    assert_eq!(outside.collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn no_function_has_two_names() {
    let project = prelude();
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    for function in functions(&project) {
        for (_, row) in rows().filter(|(_, row)| row.has(function)) {
            let covering = row.names().filter(|name| covers(name, function));
            *names.entry(function).or_default() += covering.count();
        }
    }
    names.retain(|_, count| *count > 1);
    assert_eq!(names, BTreeMap::new());
}

#[test]
fn a_position_is_an_optional_argument() {
    let project = prelude();
    let is_wrong = |function: &&str| {
        let position = infection(function).and_then(|(_, row)| row.clean_with);
        let (class, name) = function.rsplit_once("::").unwrap_or(("", function));
        let codebase = &project.codebase;
        let metadata = if class.is_empty() {
            codebase.get_function(name.as_bytes())
        } else {
            codebase.get_method(class.as_bytes(), name.as_bytes())
        };
        position.is_some_and(|position| {
            let parameters = &metadata.expect("a built-in function").parameters;
            let parameter = parameters.get(position as usize);
            parameter.is_none_or(|parameter| !parameter.flags.has_default())
        })
    };
    let functions = functions(&project).into_iter();
    assert_eq!(functions.filter(is_wrong).collect::<Vec<_>>(), [""; 0]);
}

#[test]
fn a_clean_function_is_absent() {
    assert_eq!(infection("count"), None);
    assert_eq!(infection("sprintf"), None);
    assert_eq!(infection("array_map"), None);
    assert_eq!(infection("json_encode"), None);
    assert_eq!(infection("DateTimeImmutable::format"), None);
    assert_eq!(infection("curl_strerror"), None);
}

#[test]
fn an_argument_makes_a_call_clean() {
    assert_eq!(clean_with("date"), Some(1));
    assert_eq!(clean_with("mktime"), Some(5));
    assert_eq!(clean_with("DateTimeImmutable::__construct"), Some(0));
    assert_eq!(clean_with("time"), None);
}

#[test]
fn a_group_has_one_kind() {
    let kind = |function: &str| infection(function).map(|(kind, _)| kind);
    assert_eq!(kind("curl_exec"), Some(Kind::Network));
    assert_eq!(kind("mysqli_query"), Some(Kind::Database));
    assert_eq!(kind("mysqli_result::fetch_all"), Some(Kind::Database));
    assert_eq!(kind("mysqli_sql_exception::getSqlState"), None);
}
