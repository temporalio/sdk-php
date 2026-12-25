use super::row::{Row, covers, is_a_group};
use super::{Kind, rows};
use crate::graph::FunctionId;
use crate::php::{CleanWith, Project};
use std::collections::HashMap;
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

pub fn infection(function: &str) -> Option<(Kind, &'static Row)> {
    let has = |(group, (_, row)): &&(&str, Found)| {
        covers(group, function) && !row.exceptions().any(|name| name == function)
    };
    let group = || Some(SEARCH.groups.iter().find(has)?.1);
    SEARCH.functions.get(function).copied().or_else(group)
}

pub fn clean_with(function: &str) -> Option<CleanWith> {
    let (_, row) = infection(function)?;
    let has_a_condition = row.clean_with.argument.is_some() || row.clean_with.absolute_date;
    has_a_condition.then_some(row.clean_with)
}

pub fn infected(project: &Project) -> Vec<FunctionId> {
    let functions = project.graph.functions().iter().enumerate();
    let native = functions
        .filter(|(_, function)| function.place.is_none() && infection(&function.name).is_some());
    let with_a_copy_of_a_package = native.flat_map(|(row, function)| {
        let is_a_method = function.name.contains("::");
        let copy = (!is_a_method).then(|| project.find(&function.name));
        [Some(FunctionId::new(row)), copy.flatten()]
    });
    let mut infected: Vec<_> = with_a_copy_of_a_package.flatten().collect();
    infected.sort_unstable();
    infected.dedup();
    infected
}
