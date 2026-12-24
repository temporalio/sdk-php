use super::WORKFLOW;
use super::arguments::assigned;
use super::body::{Call, Found, Hit, MethodName, Receiver};
use super::file::{Scan, text};
use super::index::Index;
use super::reach::Visit;
use crate::api::facade;
use crate::error::Result;
use crate::project::is_built_in_function;
use mago_syntax::cst;
use mago_syntax::walker::Walker;
use std::collections::HashSet;

const REPLAY: &str = "Replay can change the workflow result or its actions.";
pub(super) fn judge<'a>(index: &mut Index, visit: &Visit, call: &'a Call) -> Result<Option<&'a Hit>> {
    let mut has = |calls: &[Call], search| index.has(visit.receiver.as_deref(), visit.body.owner.as_deref(), calls, search, &mut HashSet::new());
    let (is_broken, hit) = match call {
        Call::Return(_, Some(_)) if visit.chain.len() > 1 => return Ok(None),
        Call::Return(sources, Some(hit)) | Call::Replayed(sources, hit) => (has(sources, Search::Replay)?, hit),
        Call::Guard { test, branches, hit } => (has(test, Search::Replay)? && has(branches, Search::Effect)?, hit),
        _ => return Ok(None),
    };

    Ok(is_broken.then_some(hit))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Search {
    Replay,
    Returned,
    Effect,
}
impl Index<'_> {
    pub(super) fn has(
        &mut self,
        receiver: Option<&str>,
        owner: Option<&str>,
        calls: &[Call],
        search: Search,
        seen: &mut HashSet<(Option<String>, String)>,
    ) -> Result<bool> {
        for call in calls {
            let target = match call {
                Call::Effect if search == Search::Effect => return Ok(true),
                Call::Replayed(..) => continue,
                Call::Return(inputs, _) => {
                    if search == Search::Effect || (search == Search::Returned && self.has(receiver, owner, inputs, Search::Replay, seen)?) {
                        return Ok(true);
                    }
                    continue;
                }
                Call::Guard { branches, .. } | Call::Branch { calls: branches, .. } => {
                    if self.has(receiver, owner, branches, search, seen)? {
                        return Ok(true);
                    }
                    continue;
                }
                _ if search == Search::Returned => continue,
                Call::Method { receiver: kind, name: MethodName::Known(name), .. } => {
                    if let Receiver::Class(class) = kind
                        && class.eq_ignore_ascii_case(WORKFLOW)
                    {
                        let method = name.to_ascii_lowercase();
                        if (search == Search::Replay && method == "isreplaying")
                            || (search == Search::Effect && facade::method_in_any_case(&method).is_some_and(|method| method.sends))
                        {
                            return Ok(true);
                        }
                        continue;
                    }
                    if search == Search::Effect
                        && let (Receiver::Property(key), Some(class)) = (kind, receiver)
                        && self.lineage(class)?.iter().any(|unit| unit.stubs.contains_key(key))
                    {
                        return Ok(true);
                    }
                    self.target(receiver, owner, kind, name)?
                }
                Call::Function { name, .. } => self.functions.get(name).map(|body| (None, body.clone())),
                _ => None,
            };
            if let Some((class, body)) = target
                && seen.insert((class.clone(), body.name.clone()))
            {
                let next = if search == Search::Replay { Search::Returned } else { search };
                if self.has(class.as_deref(), body.owner.as_deref(), &body.calls, next, seen)? {
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }
}

impl<'a> Scan<'a> {
    pub(super) fn inputs(&self, value: &cst::Expression, found: &Found, seen: &mut HashSet<String>) -> Vec<Call> {
        match value.unparenthesized() {
            cst::Expression::Variable(cst::Variable::Direct(var)) => {
                let name = text(var.name);
                if let Some(value) = found.values.get(&name)
                    && seen.insert(name)
                {
                    return self.inputs(value, found, seen);
                }
                vec![]
            }
            cst::Expression::UnaryPrefix(unary) => self.inputs(unary.operand, found, seen),
            cst::Expression::Binary(binary) => {
                let mut inputs = self.inputs(binary.lhs, found, seen);
                inputs.extend(self.inputs(binary.rhs, found, seen));
                inputs
            }
            cst::Expression::Conditional(item) => {
                let mut inputs = self.inputs(item.condition, found, seen);
                for value in item.then.into_iter().chain([item.r#else]) {
                    inputs.extend(self.inputs(value, found, seen));
                }
                inputs
            }
            cst::Expression::Match(item) => {
                let mut inputs = self.inputs(item.expression, found, seen);
                for arm in item.arms.iter() {
                    if let cst::MatchArm::Expression(arm) = arm {
                        inputs.extend(arm.conditions.iter().flat_map(|condition| self.inputs(condition, found, seen)));
                    }
                    inputs.extend(self.inputs(arm.expression(), found, seen));
                }
                inputs
            }
            array @ (cst::Expression::Array(_) | cst::Expression::LegacyArray(_)) => {
                let mut inputs = vec![];
                for element in array.get_array_like_elements().unwrap_or_default() {
                    if let cst::ArrayElement::KeyValue(cst::KeyValueArrayElement { value, .. })
                    | cst::ArrayElement::Value(cst::ValueArrayElement { value, .. }) = element
                    {
                        inputs.extend(self.inputs(value, found, seen));
                    }
                }
                inputs
            }
            cst::Expression::Call(cst::Call::Function(call)) if is_described_call(call) => {
                call.argument_list.arguments.iter().flat_map(|argument| self.inputs(argument.value(), found, seen)).collect()
            }
            cst::Expression::Call(call) => {
                let mut source = Found { values: found.values.clone(), ..Found::default() };
                match call {
                    cst::Call::StaticMethod(call) => self.walk_in_static_method_call(call, &mut source),
                    cst::Call::Method(call) => self.walk_in_method_call(call, &mut source),
                    cst::Call::NullSafeMethod(call) => self.walk_in_null_safe_method_call(call, &mut source),
                    cst::Call::Function(call) => self.walk_in_function_call(call, &mut source),
                }
                source.calls
            }
            _ => vec![],
        }
    }

    pub(super) fn replayed(&self, value: &cst::Expression, found: &mut Found) {
        let sources = self.inputs(value, found, &mut HashSet::new());
        if !sources.is_empty() {
            found.calls.push(Call::Replayed(sources, self.replay_hit(value)));
        }
    }

    pub(super) fn replayed_arguments(&self, list: &cst::ArgumentList, found: &mut Found) {
        for argument in list.arguments.iter() {
            self.replayed(argument.value(), found);
        }
    }

    pub(super) fn replay_hit(&self, value: &cst::Expression) -> Hit {
        Hit { construct: "Workflow::isReplaying()".into(), reason: REPLAY, place: self.place(value) }
    }

    pub(super) fn is_logger(&self, value: &cst::Expression, found: &Found) -> bool {
        matches!(assigned(value, found), cst::Expression::Call(cst::Call::StaticMethod(call))
            if self.class_receiver(call.class).is_some_and(|(_, class)| class.eq_ignore_ascii_case(WORKFLOW))
                && matches!(self.method_name(&call.method, found), MethodName::Known(name) if name.eq_ignore_ascii_case("getLogger")))
    }
}

pub(super) fn is_choice(value: &cst::Expression) -> bool {
    match value.unparenthesized() {
        cst::Expression::Conditional(_) | cst::Expression::Match(_) => true,
        cst::Expression::Binary(binary) => {
            matches!(binary.operator, cst::BinaryOperator::And(_) | cst::BinaryOperator::Or(_) | cst::BinaryOperator::LowAnd(_) | cst::BinaryOperator::LowOr(_))
        }
        _ => false,
    }
}

pub(super) fn is_described_call(call: &cst::FunctionCall) -> bool {
    matches!(call.function, cst::Expression::Identifier(identifier) if is_built_in_function(&text(identifier.last_segment()).to_ascii_lowercase()))
}
