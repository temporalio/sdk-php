use super::carbon::infection_of_carbon;
use super::client::infection_of_the_client;
use super::replay::infection_of_the_replay;
use super::row::{Row, covers, is_a_group};
use super::uuid::infection_of_an_uuid;
use super::{Kind, rows};
use crate::graph::FunctionId;
use crate::kind::Infection;
use crate::php::{CleanWith, Project};
use crate::temporal::closed::is_closed;
use std::collections::{BTreeMap, HashMap};
use std::sync::LazyLock;

type Found = (Kind, &'static Row);

struct Search {
    functions: HashMap<&'static str, Found>,
    groups: Vec<(&'static str, Found)>,
}

static SEARCH: LazyLock<Search> = LazyLock::new(|| {
    let names = rows().flat_map(|found| found.1.names().map(move |name| (name, found)));
    let (groups, functions): (Vec<_>, Vec<_>) = names.partition(|(name, _)| is_a_group(name));
    Search {
        functions: functions.into_iter().collect(),
        groups,
    }
});

pub fn infection(name: &str) -> Option<(Kind, &'static Row)> {
    let has = |(group, (_, row)): &&(&str, Found)| {
        covers(group, name) && !row.exceptions().any(|exception| exception == name)
    };
    let group = || Some(SEARCH.groups.iter().find(has)?.1);
    let function = SEARCH.functions.get(name).copied().or_else(group);
    let of_a_package = || {
        infection_of_carbon(name)
            .or_else(|| infection_of_the_client(name))
            .or_else(|| infection_of_an_uuid(name))
            .or_else(|| infection_of_the_replay(name))
    };
    function.or_else(of_a_package)
}

pub fn clean_with(function: &str) -> Option<CleanWith> {
    infection(function)?.1.clean_with
}

pub fn infected(project: &Project) -> BTreeMap<FunctionId, Infection> {
    let functions = project.graph.functions().iter().enumerate();
    let known_by_name = functions.filter(|(_, function)| {
        let place = function.place.as_ref();
        place.is_none_or(|place| is_closed(&place.file))
    });
    let in_the_table = known_by_name.filter_map(|(row, function)| {
        let infection = Infection::of_a_call(kind_of(&function.name)?);
        let is_a_method = function.name.contains("::");
        let copy = (!is_a_method).then(|| project.find(&function.name));
        let functions = [Some(FunctionId::new(row)), copy.flatten()];
        Some(
            functions
                .into_iter()
                .flatten()
                .map(move |row| (row, infection)),
        )
    });
    let static_state = project.static_state.iter();
    let infection = Infection::of_a_variable(Kind::StaticState);
    let static_state = static_state.map(|function| (*function, infection));
    in_the_table.flatten().chain(static_state).collect()
}

fn kind_of(function: &str) -> Option<Kind> {
    let (kind, row) = infection(function)?;
    let is_infected = !matches!(row.clean_with, Some(CleanWith::NotKnown(_)));
    is_infected.then_some(kind)
}
