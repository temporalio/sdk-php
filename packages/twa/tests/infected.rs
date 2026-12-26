use mago_prelude::Prelude;
use std::collections::{BTreeMap, HashSet};
use twa::php::CleanWith::{AbsoluteText, AbsoluteTextOrArgument, Argument, CompleteFormat, Date};
use twa::php::Project;
use twa::temporal::BORDERS;
use twa::temporal::infected::{Kind, clean_with, covers, infection, is_a_group, rows};

fn prelude() -> Project {
    Project::read(vec![], BORDERS).expect("the built-in functions")
}

fn functions(project: &Project) -> HashSet<&str> {
    let functions = project.graph.functions().iter();
    functions.map(|function| function.name.as_str()).collect()
}

fn names() -> Vec<&'static str> {
    rows().flat_map(|(_, row)| row.names()).collect()
}

#[test]
fn each_name_is_a_built_in_function() {
    let project = prelude();
    let functions = functions(&project);
    let names = rows().flat_map(|(_, row)| row.names().chain(row.exceptions()));
    let is_absent = |name: &&str| {
        let mut functions_of_a_group = functions.iter().filter(|_| is_a_group(name));
        !functions.contains(name) && !functions_of_a_group.any(|function| covers(name, function))
    };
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
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for name in names().into_iter().filter(|name| !is_a_group(name)) {
        *counts.entry(name).or_default() += 1;
    }
    let groups: Vec<_> = rows()
        .flat_map(|(_, row)| row.names().map(move |name| (name, row)))
        .filter(|(name, _)| is_a_group(name))
        .collect();
    for function in functions(&project) {
        let covering = groups.iter().filter(|(name, row)| {
            covers(name, function) && !row.exceptions().any(|name| name == function)
        });
        *counts.entry(function).or_default() += covering.count();
    }
    counts.retain(|_, count| *count > 1);
    assert_eq!(counts, BTreeMap::new());
}

#[test]
fn a_position_is_an_optional_argument() {
    let prelude = Prelude::build().metadata;
    let is_optional = |name: &str, position: usize| {
        let function = match name.split_once("::") {
            Some((class, method)) => prelude.get_method(class.as_bytes(), method.as_bytes()),
            None => prelude.get_function(name.as_bytes()),
        };
        let parameters = &function.expect("a built-in function").parameters;
        let parameter = parameters.get(position);
        parameter.is_some_and(|parameter| parameter.flags.has_default())
    };
    let positions = names()
        .into_iter()
        .filter_map(|name| match clean_with(name)? {
            Argument(position) | AbsoluteTextOrArgument(position) => Some((name, position)),
            _ => None,
        });
    let wrong = positions.filter(|(name, position)| !is_optional(name, *position));
    assert_eq!(wrong.collect::<Vec<_>>(), [("", 0); 0]);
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
fn a_key_of_a_map_is_clean() {
    assert_eq!(infection("spl_object_id"), None);
    assert_eq!(infection("spl_object_hash"), None);
    assert_eq!(infection("SplObjectStorage::getHash"), None);
}

#[test]
fn each_class_of_carbon_has_the_row_of_its_function() {
    let kind = |function: &str| infection(function).map(|(kind, _)| kind);
    assert_eq!(kind("Carbon\\Traits\\Creator::now"), Some(Kind::Time));
    assert_eq!(kind("Carbon\\FactoryImmutable::now"), Some(Kind::Time));
    assert_eq!(kind("Carbon\\Traits\\Test::sleep"), Some(Kind::Wait));
    assert_eq!(
        kind("Carbon\\CarbonInterface::isCurrentMonth"),
        Some(Kind::Time)
    );
    assert_eq!(kind("Carbon\\CarbonInterface::isLastOfMonth"), None);
    assert_eq!(kind("Carbon\\CarbonInterval::make"), None);
    assert_eq!(kind("Carbon\\Carbon::next"), None);
    assert_eq!(kind("Carbon\\Factory::__construct"), None);
    assert_eq!(kind("Carbon\\WeekDay::next"), Some(Kind::Time));
}

#[test]
fn an_argument_makes_a_call_of_carbon_clean() {
    assert_eq!(clean_with("Carbon\\Traits\\Creator::now"), None);
    assert_eq!(
        clean_with("Carbon\\Traits\\Creator::parse"),
        Some(AbsoluteText)
    );
    assert_eq!(
        clean_with("Carbon\\Traits\\Creator::createFromFormat"),
        Some(CompleteFormat)
    );
    assert_eq!(
        clean_with("Carbon\\Traits\\Difference::diffInDays"),
        Some(Date(0))
    );
    assert_eq!(
        clean_with("Carbon\\Traits\\Comparison::isSameUnit"),
        Some(Date(1))
    );
}

#[test]
fn each_provider_of_an_identifier_has_its_kind() {
    let kind = |function: &str| infection(function).map(|(kind, _)| kind);
    assert_eq!(kind("Ramsey\\Uuid\\v4"), Some(Kind::Identifier));
    assert_eq!(kind("Ramsey\\Uuid\\Uuid::uuid4"), Some(Kind::Identifier));
    assert_eq!(kind("Ramsey\\Uuid\\Uuid::uuid5"), None);
    assert_eq!(kind("Ramsey\\Uuid\\UuidFactory::uuid"), None);
    assert_eq!(
        kind("Ramsey\\Uuid\\Generator\\CombGenerator::generate"),
        Some(Kind::Identifier)
    );
    assert_eq!(
        kind("Ramsey\\Uuid\\Provider\\Node\\RandomNodeProvider::getNode"),
        Some(Kind::Random)
    );
    assert_eq!(
        kind("Ramsey\\Uuid\\Provider\\Node\\SystemNodeProvider::getNode"),
        Some(Kind::Host)
    );
    assert_eq!(
        kind("Ramsey\\Uuid\\Provider\\Dce\\SystemDceSecurityProvider::getUid"),
        Some(Kind::Host)
    );
    assert_eq!(
        kind("Ramsey\\Uuid\\Provider\\Time\\SystemTimeProvider::getTime"),
        Some(Kind::Time)
    );
}

#[test]
fn an_argument_makes_a_call_clean() {
    assert_eq!(clean_with("date"), Some(Argument(1)));
    assert_eq!(clean_with("mktime"), Some(Argument(5)));
    assert_eq!(
        clean_with("DateTimeImmutable::__construct"),
        Some(AbsoluteText)
    );
    assert_eq!(clean_with("strtotime"), Some(AbsoluteTextOrArgument(1)));
    assert_eq!(clean_with("time"), None);
}

#[test]
fn a_group_has_one_kind() {
    let kind = |function: &str| infection(function).map(|(kind, _)| kind);
    assert_eq!(kind("curl_exec"), Some(Kind::Network));
    assert_eq!(kind("mysqli_query"), Some(Kind::Database));
    assert_eq!(kind("mysqli_result::fetch_all"), Some(Kind::Database));
    assert_eq!(kind("mysqli_sql_exception::getSqlState"), None);
    assert_eq!(kind("echo"), Some(Kind::Output));
    assert_eq!(kind("$_ENV"), Some(Kind::Host));
}
