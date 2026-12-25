use super::handler_home::{Home, Method, is_unbound};
use super::registrations::Registered;
use super::{Compiler, NULL, unsupported};
use crate::ast::{Expr, Function, Node};
use crate::error::Result;
use crate::prelude::from_callable;
use crate::routine::{Frame, Link};
use crate::tla;
use crate::types::Kind;
use serde_json::Value;
use std::rc::Rc;

pub(super) struct QuerySite {
    pub(super) name: Option<String>,
    pub(super) is_dynamic: bool,
    pub(super) function: Rc<Function>,
    pub(super) home: Home,
    pub(super) captures: Vec<String>,
    pub(super) creator: Option<Rc<Frame>>,
}

impl<'a> Compiler<'a> {
    pub(super) fn query_site(&mut self, name: Option<String>, is_dynamic: bool, callback: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let at = &callback.at;
        let (up, vars, sites) = match from_callable(callback) {
            Some(Node::Closure(function)) => {
                let captures = self.captures(&function, Some(frame))?;
                let mut vars = vec![];
                for name in &captures {
                    vars.push((name.clone(), self.captured(name, &function, frame, at)?));
                }
                let home = self.closure_home(is_dynamic, frame);
                ("c".to_string(), tla::fields(&vars), vec![(function, home, captures, String::new(), Some(frame.clone()))])
            }
            Some(Node::MethodReference { owner, name: method }) => {
                let Method { function, home, owner } = self.handler_method(&owner, &method, is_dynamic, frame, at)?;
                let vars: Vec<_> = owner.into_iter().map(|owner| ("this".to_string(), owner)).collect();
                let captures = vars.iter().map(|(name, _)| name.clone()).collect();
                ("0".into(), tla::fields(&vars), vec![(function, home, captures, String::new(), None)])
            }
            _ => {
                let kind = self.types.of(callback, &frame.environment)?;
                if kind.kind != Kind::Closure || kind.nullable || kind.closures.is_empty() {
                    return unsupported(at, "handler that the model does not know");
                }
                let closure = self.expression(callback, frame)?;
                let mut sites = vec![];
                for creation in self.creations(&kind, at)? {
                    let (function, home) = self.created_handler(&creation, is_dynamic, at);
                    let (_, captures, entry, creator) = creation;
                    sites.push((function, home, captures, entry, creator));
                }
                (format!("{closure}.up"), format!("{closure}.vars"), sites)
            }
        };
        if sites.iter().any(|(function, ..)| is_unbound(function)) {
            return unsupported(at, "query handler that PHP cannot bind to the workflow, because the SDK answers each query with an error");
        }
        let mut numbers = vec![];
        for (function, home, captures, entry, creator) in sites {
            let number = self.add_query_site(QuerySite { name: name.clone(), is_dynamic, function, home, captures, creator });
            numbers.push((entry, number));
        }
        let site = match &numbers[..] {
            [(_, number)] => number.to_string(),
            _ => {
                let closure = self.expression(callback, frame)?;
                let cases: Vec<_> = numbers.iter().map(|(entry, number)| format!("{closure}.pc = {} -> {number}", tla::string(entry))).collect();
                format!("(CASE {})", cases.join(" [] "))
            }
        };

        Ok(tla::record(&[("site", site), ("up", up), ("vars", vars)]))
    }

    fn add_query_site(&mut self, site: QuerySite) -> usize {
        self.query_sites.push(site);

        self.query_sites.len()
    }

    pub fn registered_query(&mut self, name: &str, arguments: &[Value], is_dynamic: bool) -> Result<String> {
        let mut cases = vec![];
        for number in 0..self.query_sites.len() {
            let QuerySite { name: known, is_dynamic: takes_each, function, home, captures, creator } = &self.query_sites[number];
            if *takes_each != is_dynamic || known.as_ref().is_some_and(|known| known != name) {
                continue;
            }
            let (function, home, captures, creator) = (function.clone(), home.clone(), captures.clone(), creator.clone());
            let delivery = Registered { kind: "query", name, arguments, is_dynamic };
            let environment = self.registered_environment(&function, &delivery, &home, creator.as_ref(), &function.at)?;
            let values = self.registered_values(&function, &delivery, &home.scope)?;
            let link = if creator.is_some() { Link::Condition } else { Link::None };
            let frame = Frame::new(environment, creator.as_ref().map_or(0, |creator| creator.routine), link, creator);
            let held = captures.iter().map(|name| (name.clone(), format!("closure.vars.{}", tla::identifier(name))));
            self.bind_values(&frame, &held.collect::<Vec<_>>());
            frame.bindings.borrow_mut().extend(function.parameters.iter().map(|parameter| parameter.name.clone()).zip(values));
            cases.push(format!("closure.site = {} -> {}", number + 1, self.query_value(name, frame)?));
        }

        Ok(if cases.is_empty() { NULL.into() } else { format!("CASE {}", cases.join(" [] ")) })
    }
}
