use super::callees::{Callee, Callees};
use super::classes::Classes;
use super::clean_calls::CleanCalls;
use super::defaults::{DefaultValue, Defaults};
use super::site::Site;
use crate::graph::{Argument, Call, Function, FunctionId, ParameterId, Target};
use foldhash::{HashMap, HashSet};
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_word::Word;
use std::collections::VecDeque;

pub struct Linked {
    pub exact: Vec<Function>,
    pub general: HashMap<FunctionId, FunctionId>,
    pub starts: Vec<Start>,
    pub calls: Vec<Call>,
}

pub struct Start {
    pub class: Word,
    pub method: FunctionId,
    pub row: FunctionId,
}

pub fn link<'c>(
    classes: Classes<'c>,
    clean_calls: &'c CleanCalls,
    defaults: Defaults,
    mut sites: Vec<Site>,
    starts: Vec<(&'c ClassLikeMetadata, FunctionId)>,
) -> Linked {
    sites.sort_by_key(|site| site.caller);
    let mut rows = Rows {
        classes,
        clean_calls,
        defaults,
        depend_on_class: depend_on_class(classes, &sites),
        ids: HashMap::default(),
        general: HashMap::default(),
        exact: vec![],
        waiting: VecDeque::new(),
        calls: vec![],
    };
    for (row, site) in sites.iter().enumerate() {
        rows.add_calls(row, site, classes.exact_class_around(site.caller));
    }
    let starts = starts
        .into_iter()
        .flat_map(|(class, method)| rows.starts(class, method));
    let starts = starts.collect();
    while let Some((function, class)) = rows.waiting.pop_front() {
        let first = sites.partition_point(|site| site.caller < function);
        let sites = sites.iter().enumerate().skip(first);
        for (row, site) in sites.take_while(|(_, site)| site.caller == function) {
            rows.add_calls(row, site, Some(class));
        }
    }
    Linked {
        exact: rows.exact,
        general: rows.general,
        starts,
        calls: rows.calls,
    }
}

fn depend_on_class(classes: Classes, sites: &[Site]) -> HashSet<FunctionId> {
    let outermost = |function| classes.functions.outermost(function);
    let mut found = HashSet::default();
    loop {
        let before = found.len();
        for site in sites {
            let depends = site.functions().any(|callee| match callee {
                Callee::OfCaller(_) => true,
                Callee::ForClassOfCaller(function) => found.contains(&outermost(*function)),
                Callee::ForAnyClass(_) | Callee::ForClass(..) => false,
            });
            if depends {
                found.insert(outermost(site.caller));
            }
        }
        if found.len() == before {
            return found;
        }
    }
}

type Class<'c> = Option<&'c ClassLikeMetadata>;

struct Rows<'c> {
    classes: Classes<'c>,
    clean_calls: &'c CleanCalls,
    defaults: Defaults,
    depend_on_class: HashSet<FunctionId>,
    ids: HashMap<(FunctionId, Word), FunctionId>,
    general: HashMap<FunctionId, FunctionId>,
    exact: Vec<Function>,
    waiting: VecDeque<(FunctionId, &'c ClassLikeMetadata)>,
    calls: Vec<Call>,
}

impl<'c> Rows<'c> {
    fn starts(&mut self, class: &'c ClassLikeMetadata, method: FunctionId) -> Vec<Start> {
        let row = self.row(method, Some(class));
        let defaults = self.defaults.of(row).iter().map(|default| default.function);
        let rows = std::iter::once(row).chain(defaults);
        let starts = rows.map(|row| Start {
            class: class.name,
            method,
            row,
        });
        starts.collect()
    }

    fn add_calls(&mut self, row: usize, site: &Site, class: Class<'c>) {
        let arguments = site.arguments.iter().map(|argument| Argument {
            position: argument.position,
            value: self.target(&argument.value, class),
        });
        let arguments = arguments.collect();
        let target = self.target(&site.target, class);
        let call = Call {
            caller: self.row(site.caller, class),
            site: row as u32,
            name: site.name.clone(),
            line: site.line,
            target: self.clean_calls.examine(target, &site.written),
            arguments,
        };
        self.calls.extend(self.defaults.calls(&call, &site.filled));
        self.calls.push(call);
    }

    fn target(&mut self, callees: &Callees, class: Class<'c>) -> Target {
        let mut functions = vec![];
        let mut of_caller = Target::default();
        for callee in &callees.functions {
            match callee {
                Callee::ForAnyClass(function) => functions.push(*function),
                Callee::ForClass(function, name) => {
                    let class = self.classes.find(name.as_bytes());
                    functions.push(self.row(*function, class));
                }
                Callee::ForClassOfCaller(function) => functions.push(self.row(*function, class)),
                Callee::OfCaller(callee) => {
                    let wanted = class.and_then(|class| self.classes.wanted(&callee.wanted, class));
                    let target = match wanted {
                        Some(callees) => self.target(&callees, class),
                        None => self.target(&callee.for_any_class, class),
                    };
                    of_caller = of_caller.join(target);
                }
            }
        }
        let parameters = callees.parameters.iter().map(|parameter| ParameterId {
            function: self.row(parameter.function, class),
            ..*parameter
        });
        let target = Target {
            parameters: parameters.collect(),
            unknown: callees.unknown,
            nothing: callees.nothing,
            functions,
        };
        target.join(of_caller)
    }

    fn row(&mut self, function: FunctionId, class: Class<'c>) -> FunctionId {
        let Some(class) = class.filter(|class| self.is_special(function, class)) else {
            return function;
        };
        if let Some(row) = self.ids.get(&(function, class.name)) {
            return *row;
        }
        let functions = self.classes.functions;
        let general = functions.row(function);
        let outer = general.container;
        let container = outer.map(|outer| self.row(outer, Some(class)));
        let row = FunctionId::new(functions.len() + self.exact.len());
        self.exact.push(Function {
            container,
            ..general.clone()
        });
        self.ids.insert((function, class.name), row);
        self.general.insert(row, function);
        self.waiting.push_back((function, class));
        for default in self.defaults.of(function).to_vec() {
            let function = self.row(default.function, Some(class));
            self.defaults.add(
                row,
                DefaultValue {
                    function,
                    ..default
                },
            );
        }
        row
    }

    fn is_special(&self, function: FunctionId, class: &ClassLikeMetadata) -> bool {
        let outermost = self.classes.functions.outermost(function);
        let around = self.classes.exact_class_around(function);
        self.depend_on_class.contains(&outermost)
            && around.is_none_or(|around| around.name != class.name)
    }
}
