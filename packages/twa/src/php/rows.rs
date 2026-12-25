use super::callees::{Callee, Callees};
use super::classes::Classes;
use super::clean_calls::CleanCalls;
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
    mut sites: Vec<Site>,
    starts: Vec<(&'c ClassLikeMetadata, FunctionId)>,
) -> Linked {
    sites.sort_by_key(|site| site.caller);
    let mut rows = Rows {
        classes,
        clean_calls,
        depend_on_class: depend_on_class(classes, &sites),
        ids: HashMap::default(),
        general: HashMap::default(),
        exact: vec![],
        waiting: VecDeque::new(),
    };
    let general = sites.iter().enumerate().map(|(row, site)| {
        let class = classes.exact_class_around(site.caller);
        rows.call(row, site, class)
    });
    let mut calls: Vec<_> = general.collect();
    let starts = starts.into_iter().map(|(class, method)| Start {
        class: class.name,
        method,
        row: rows.row(method, Some(class)),
    });
    let starts = starts.collect();
    while let Some((function, class)) = rows.waiting.pop_front() {
        let first = sites.partition_point(|site| site.caller < function);
        let sites = sites.iter().enumerate().skip(first);
        let sites = sites.take_while(|(_, site)| site.caller == function);
        calls.extend(sites.map(|(row, site)| rows.call(row, site, Some(class))));
    }
    Linked {
        exact: rows.exact,
        general: rows.general,
        starts,
        calls,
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
    depend_on_class: HashSet<FunctionId>,
    ids: HashMap<(FunctionId, Word), FunctionId>,
    general: HashMap<FunctionId, FunctionId>,
    exact: Vec<Function>,
    waiting: VecDeque<(FunctionId, &'c ClassLikeMetadata)>,
}

impl<'c> Rows<'c> {
    fn call(&mut self, row: usize, site: &Site, class: Class<'c>) -> Call {
        let arguments = site.arguments.iter().map(|argument| Argument {
            position: argument.position,
            value: self.target(&argument.value, class),
        });
        let arguments = arguments.collect();
        let target = self.target(&site.target, class);
        Call {
            caller: self.row(site.caller, class),
            site: row as u32,
            name: site.name.clone(),
            line: site.line,
            target: self.clean_calls.examine(target, &site.written),
            arguments,
        }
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
        row
    }

    fn is_special(&self, function: FunctionId, class: &ClassLikeMetadata) -> bool {
        let outermost = self.classes.functions.outermost(function);
        let around = self.classes.exact_class_around(function);
        self.depend_on_class.contains(&outermost)
            && around.is_none_or(|around| around.name != class.name)
    }
}
