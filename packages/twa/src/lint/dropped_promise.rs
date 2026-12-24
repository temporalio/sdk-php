use super::arguments::assigned;
use super::body::{Call, Found, Hit, Receiver};
use super::file::{Scan, text};
use super::index::Index;
use super::reach::Visit;
use crate::api::facade;
use crate::error::Result;
use mago_syntax::cst;
use mago_syntax::walker::Walker;
use std::collections::HashSet;

pub(super) fn judge<'a>(index: &mut Index, visit: &Visit, stub: &Option<String>, hit: &'a Hit) -> Result<Option<&'a Hit>> {
    let is_promise = match (stub, &visit.receiver) {
        (None, _) => true,
        (Some(stub), Some(class)) => index.lineage(class)?.iter().any(|unit| unit.stubs.get(stub) == Some(&true)),
        (Some(_), None) => false,
    };

    Ok(is_promise.then_some(hit))
}

pub(super) const DROPPED: &str = "dropped promise";

pub(super) const AWAITED_STUBS: [&str; 4] = ["newactivitystub", "newuntypedactivitystub", "newchildworkflowstub", "newuntypedchildworkflowstub"];

pub(super) const STUBS: [&str; 5] =
    ["newnexusservicestub", "newuntypednexusservicestub", "newexternalworkflowstub", "newuntypedexternalworkflowstub", "newcontinueasnewstub"];

pub(super) const VARIABLE_READERS: [&str; 3] = ["compact", "extract", "get_defined_vars"];

pub(super) const EACH_VARIABLE: &str = "";
impl<'a> Scan<'a> {
    pub(super) fn stub(&self, value: &cst::Expression, found: &Found) -> Option<bool> {
        let cst::Expression::Call(cst::Call::StaticMethod(call)) = assigned(value, found) else { return None };
        let maker = self.workflow_method(call, found)?;

        if AWAITED_STUBS.contains(&maker.as_str()) { Some(true) } else { STUBS.contains(&maker.as_str()).then_some(false) }
    }

    pub(super) fn promise(&self, value: &cst::Expression, found: &Found) -> Option<Call> {
        let value = value.unparenthesized();
        let (stub, callee) = match value {
            cst::Expression::Call(cst::Call::StaticMethod(call))
                if self.workflow_method(call, found).and_then(|name| facade::method_in_any_case(&name)).is_some_and(|method| method.needs_yield) =>
            {
                (None, format!("{}::{}", self.source(call.class), self.source(&call.method)))
            }
            cst::Expression::Call(cst::Call::Method(call)) => {
                let stub = match (self.stub(call.object, found), self.receiver(call.object, found)) {
                    (Some(true), _) => None,
                    (None, Some(Receiver::Property(name))) => Some(name),
                    _ => return None,
                };
                (stub, format!("{}->{}", self.source(call.object), self.source(&call.method)))
            }
            _ => return None,
        };

        Some(Call::Promise { stub, hit: Hit { construct: format!("{callee}()"), reason: DROPPED, place: self.place(value) } })
    }

    pub(super) fn promises(&self, value: &cst::Expression, found: &Found) -> Vec<Call> {
        match value.unparenthesized().get_array_like_elements() {
            Some(items) => items
                .iter()
                .filter_map(|item| match item {
                    cst::ArrayElement::Value(item) => self.promise(item.value, found),
                    cst::ArrayElement::KeyValue(item) => self.promise(item.value, found),
                    _ => None,
                })
                .collect(),
            None => self.promise(value, found).into_iter().collect(),
        }
    }

    pub(super) fn report_unread(&self, parameters: &cst::FunctionLikeParameterList, block: &cst::Block, found: &mut Found) {
        let mut read = HashSet::new();
        Reads.walk_function_like_parameter_list(parameters, &mut read);
        Reads.walk_block(block, &mut read);
        for (variable, promise) in found.promises.drain(..) {
            if !read.contains(&variable) && !read.contains(EACH_VARIABLE) {
                found.calls.push(promise);
            }
        }
    }
}

pub(super) fn list_variable(target: &cst::Expression) -> Option<String> {
    match target {
        cst::Expression::Variable(cst::Variable::Direct(variable)) => Some(text(variable.name)),
        cst::Expression::ArrayAppend(append) => list_variable(append.array),
        cst::Expression::ArrayAccess(access) => list_variable(access.array),
        _ => None,
    }
}

pub(super) struct Reads;
impl Reads {
    pub(super) fn written(&self, target: &cst::Expression, read: &mut HashSet<String>) {
        match target {
            cst::Expression::Variable(cst::Variable::Direct(_)) => {}
            cst::Expression::ArrayAppend(append) => self.written(append.array, read),
            cst::Expression::ArrayAccess(access) => {
                self.written(access.array, read);
                self.walk_expression(access.index, read);
            }
            target => self.walk_expression(target, read),
        }
    }
}

impl<'ast, 'arena> Walker<'ast, 'arena, HashSet<String>> for Reads {
    fn walk_assignment(&self, assignment: &'ast cst::Assignment<'arena>, read: &mut HashSet<String>) {
        match assignment.operator {
            cst::AssignmentOperator::Assign(_) => self.written(assignment.lhs, read),
            _ => self.walk_expression(assignment.lhs, read),
        }
        self.walk_expression(assignment.rhs, read);
    }

    fn walk_in_direct_variable(&self, variable: &'ast cst::DirectVariable<'arena>, read: &mut HashSet<String>) {
        read.insert(text(variable.name));
    }

    fn walk_in_indirect_variable(&self, _variable: &'ast cst::IndirectVariable<'arena>, read: &mut HashSet<String>) {
        read.insert(EACH_VARIABLE.into());
    }

    fn walk_in_nested_variable(&self, _variable: &'ast cst::NestedVariable<'arena>, read: &mut HashSet<String>) {
        read.insert(EACH_VARIABLE.into());
    }

    fn walk_in_function_call(&self, call: &'ast cst::FunctionCall<'arena>, read: &mut HashSet<String>) {
        if let cst::Expression::Identifier(name) = call.function
            && VARIABLE_READERS.contains(&text(name.value()).to_ascii_lowercase().as_str())
        {
            read.insert(EACH_VARIABLE.into());
        }
    }
}
