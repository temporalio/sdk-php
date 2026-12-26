use super::meaning::meaning;
use super::stubs::{is_a_workflow, stub_of_type};
use crate::flow::{Action, Case, Check, Kind, Step, Test, Tree};
use crate::graph::{Call, FunctionId, Link, Mark, spread};
use crate::php::{Families, Project};
use crate::temporal::attributes::STUBS;
use std::collections::{BTreeSet, HashMap};

const OF_PROMISES: [&str; 9] = [
    "then",
    "catch",
    "finally",
    "otherwise",
    "always",
    "cancel",
    "execute",
    "getresult",
    "compensate",
];

pub struct Reach {
    steps: BTreeSet<FunctionId>,
    generators: BTreeSet<FunctionId>,
    names: BTreeSet<String>,
    methods: BTreeSet<(String, String)>,
    inside: HashMap<(FunctionId, FunctionId), FunctionId>,
}

impl Reach {
    pub fn of(project: &Project) -> Self {
        let graph = &project.graph;
        let own = (0..graph.functions().len()).map(FunctionId::new);
        let own = own.filter(|function| project.is_own(*function));
        let own: BTreeSet<_> = own.collect();
        let generators = own.iter().copied();
        let generators = generators.filter(|function| {
            let tree = project.tree(*function);
            tree.is_some_and(is_a_generator)
        });
        let generators: BTreeSet<_> = generators.collect();
        let of_stubs = project.families.methods_with(STUBS);
        let mut names: BTreeSet<_> = of_stubs.map(|name| name.to_string()).collect();
        let mut steps = BTreeSet::new();
        for _ in 0..2 {
            let calls = graph.calls().iter();
            let calls = calls.filter(|call| own.contains(&call.caller));
            let calls = calls.filter(|call| is_a_step(project, call, &names));
            let sources = calls.map(|call| call.caller).chain(generators.clone());
            let sources: BTreeSet<_> = sources.collect();
            let sources: Vec<_> = sources.into_iter().collect();
            let possible = spread(graph, &sources).possible;
            let marked = own.iter().copied().filter(|function| {
                let mut links = possible.of(*function);
                links.any(|link: Link| link.mark != Mark::NotKnown)
            });
            steps = marked.collect();
            let methods = steps.iter().map(|function| &graph.function(*function).name);
            names.extend(methods.filter_map(|name| Some(method_of(name)?.to_ascii_lowercase())));
        }
        let methods = steps.iter().filter_map(|function| {
            let name = graph.function(*function).name.to_ascii_lowercase();
            let (class, method) = name.rsplit_once("::")?;
            Some((class.to_string(), method.to_string()))
        });
        let methods = methods.collect();
        let rows = (0..graph.functions().len()).map(FunctionId::new);
        let inside = rows.filter_map(|row| {
            let outer = graph.function(row).container?;
            Some(((project.general(row), outer), row))
        });
        Self {
            steps,
            generators,
            names,
            methods,
            inside: inside.collect(),
        }
    }

    pub fn is_a_step(&self, function: FunctionId) -> bool {
        self.steps.contains(&function)
    }

    pub fn is_a_generator(&self, function: FunctionId) -> bool {
        self.generators.contains(&function)
    }

    pub fn can_be_a_step(&self, method: &str) -> bool {
        let method = method.to_ascii_lowercase();
        self.names.contains(&method) || OF_PROMISES.contains(&method.as_str())
    }

    pub fn has_a_step(&self, classes: &str, method: &str, families: &Families) -> bool {
        let method = method.to_ascii_lowercase();
        let mut methods = self.methods.iter().filter(|(_, own)| *own == method);
        methods.any(|(own, _)| {
            let mut classes = classes.split('|');
            classes.any(|class| families.is_a(own, class) == Some(true))
        })
    }

    pub fn inside(&self, function: FunctionId, outer: FunctionId) -> FunctionId {
        let row = self.inside.get(&(function, outer));
        row.copied().unwrap_or(function)
    }
}

fn is_a_step(project: &Project, call: &Call, names: &BTreeSet<String>) -> bool {
    let (class, method) = call.name.rsplit_once("::").unwrap_or(("", &call.name));
    meaning(&call.name).is_some()
        || stub_of_type(class, &project.families).is_some()
        || (call.target.nothing && is_a_workflow(class, &project.families))
        || (call.target.unknown.is_some() && names.contains(&method.to_ascii_lowercase()))
}

fn method_of(name: &str) -> Option<&str> {
    name.rsplit_once("::").map(|(_, method)| method)
}

fn is_a_generator(tree: &Tree) -> bool {
    has_a_yield(&tree.steps)
}

fn has_a_yield(steps: &[Step]) -> bool {
    steps.iter().any(|step| match &step.action {
        Action::Yield(_) => true,
        Action::Choice(choice) => {
            in_a_test(&choice.test) || has_a_yield(&choice.then) || has_a_yield(&choice.otherwise)
        }
        Action::Switch(cases) => cases.iter().any(in_a_case),
        Action::Loop(repeat) => {
            let is_in_the_check = match &repeat.kind {
                Kind::Endless => false,
                Kind::While(check) | Kind::DoWhile(check) | Kind::Each(check) => in_a_check(check),
            };
            is_in_the_check || has_a_yield(&repeat.body) || has_a_yield(&repeat.next)
        }
        Action::Try(attempt) => {
            let mut catches = attempt.catches.iter();
            has_a_yield(&attempt.body)
                || has_a_yield(&attempt.last)
                || catches.any(|catch| has_a_yield(&catch.body))
        }
        _ => false,
    })
}

fn in_a_case(case: &Case) -> bool {
    case.check.as_ref().is_some_and(in_a_check) || has_a_yield(&case.body)
}

fn in_a_check(check: &Check) -> bool {
    has_a_yield(&check.steps) || in_a_test(&check.test)
}

fn in_a_test(test: &Test) -> bool {
    match test {
        Test::Ask(_) => false,
        Test::Both(first, second) | Test::Either(first, second) => {
            in_a_test(first) || in_a_check(second)
        }
    }
}
