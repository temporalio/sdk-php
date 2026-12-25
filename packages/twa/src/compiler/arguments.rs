use super::text_in::referenced;
use super::{Compiler, OPAQUE, REFERENCE_ARGUMENT, unsupported};
use crate::api::{self};
use crate::ast::{Argument, At, Expr, Function, Node};
use crate::callable_value::UNKNOWN_CALLABLE;
use crate::callable_value::is_optional_callable;
use crate::compiler::CONSTRUCTOR;
use crate::error::{Error, Result};
use crate::routine::{Frame, cell};
use crate::tla;
use crate::types::Kind;
use crate::types::{Misbinding, Type, argument, bind, is_unpacked};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn overwrites(&mut self, name: &str, frame: &Frame, at: &At) -> Result<String> {
        self.raise("Error", tla::string(&format!("Named parameter ${name} overwrites previous argument")), frame, at)
    }

    pub(super) fn arguments(
        &mut self,
        scope: &str,
        method: &Function,
        arguments: &[Argument],
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<Option<Vec<(String, String)>>> {
        self.callers.insert(frame.environment.class.clone());
        let arguments = &self.types.with_closures(scope, method, arguments, &frame.environment)?;
        let bound = match bind(&method.parameters, arguments) {
            Ok(bound) => bound,
            Err(Misbinding::Repeated(name) | Misbinding::Overwrites(name)) => return self.overwrites(&name, frame, at).map(|_| None),
            Err(Misbinding::Unknown(name, _)) => return self.raise("Error", tla::string(&format!("Unknown named parameter ${name}")), frame, at).map(|_| None),
            Err(Misbinding::Refused(at, reason)) => return unsupported(&at, reason),
        };
        let expressions: Vec<&Expr> =
            arguments.iter().map(|argument| if let Node::Unpack(list) = &argument.value.node { list } else { &argument.value }).collect();
        self.assume_array(arguments, frame)?;
        expressions.iter().for_each(|expression| self.follow_input(expression));
        let mut values = self.operands(&expressions, frame)?;
        if let Some(argument) =
            arguments.iter().find(|argument| is_unpacked(argument)).filter(|_| method.parameters.iter().any(|parameter| !parameter.variadic))
        {
            self.assume_safe("the items of the argument unpacking", "the items fit the parameters", "the argument unpacking", &argument.value.at);
        }
        let nullable = if self.pure { vec![] } else { self.nullable_arguments(scope, method, &bound, arguments, frame)? };
        self.reject_null(&nullable, &mut values, frame, at)?;
        let mut result = vec![];
        for (position, parameter) in method.parameters.iter().enumerate() {
            if parameter.by_reference {
                let given = bound[position].map(|index| (index, &arguments[index].value));
                match given.map(|(index, value)| (index, referenced(value))) {
                    Some((index, Some(name))) if !self.pure => values[index] = name.into(),
                    Some((_, Some(_))) => return unsupported(at, "effect in a condition"),
                    _ => return unsupported(given.map_or(at, |(_, value)| &value.at), REFERENCE_ARGUMENT),
                }
            }
            if parameter.variadic && self.types.has_unknown_rest(arguments, position, &frame.environment)? {
                self.types.learn_parameter(method, parameter, Type::opaque("array"))?;
                result.push((parameter.name.clone(), OPAQUE.into()));
                continue;
            }
            if parameter.variadic {
                for argument in arguments.iter().skip(position) {
                    let passed = match &argument.value.node {
                        Node::Unpack(list) => self.types.of(list, &frame.environment)?.element_or_mixed(),
                        _ => self.types.of(&argument.value, &frame.environment)?,
                    };
                    if let Some(hint) = &parameter.hint
                        && !self.fits(hint, &passed, scope)?
                        && !self.assumes_fit(&passed, hint, &format!("the argument ${} of {scope}::{}()", parameter.name, method.name), &argument.value.at)?
                    {
                        return unsupported(&argument.value.at, format_args!("argument that can fail the type of the parameter ${}", parameter.name));
                    }
                    self.types.learn_parameter(method, parameter, Type::list(Some(passed)))?;
                }
                let first = arguments.iter().position(is_unpacked).unwrap_or(arguments.len());
                let listed = values[..first].iter().skip(position).enumerate();
                let listed = tla::sequence(listed.map(|(key, value)| tla::entry(&key.to_string(), value)));
                let rest = values[first..].iter().fold(listed, |rest, list| format!("Merged({rest}, {list})"));
                result.push((parameter.name.clone(), rest));
                continue;
            }
            let is_unknown_callable =
                |passed: &Type| method.name == CONSTRUCTOR && is_optional_callable(parameter) && passed.kind != Kind::Null && passed.closures.is_empty();
            let value = match (bound[position], &parameter.default) {
                (Some(index), _) if is_unpacked(&arguments[index]) => {
                    if is_unknown_callable(&self.types.given(&arguments[index].value, &frame.environment)?) {
                        return unsupported(&arguments[index].value.at, UNKNOWN_CALLABLE);
                    }
                    self.types.learn_parameter(method, parameter, self.types.given(&arguments[index].value, &frame.environment)?)?;
                    OPAQUE.into()
                }
                (Some(index), _) => {
                    let passed = self.types.of(&arguments[index].value, &frame.environment)?;
                    if is_unknown_callable(&passed) {
                        return unsupported(&arguments[index].value.at, UNKNOWN_CALLABLE);
                    }
                    if let Some(hint) = &parameter.hint
                        && !nullable.contains(&index)
                        && !self.fits(hint, &passed, scope)?
                        && !self.assumes_fit(
                            &passed,
                            hint,
                            &format!("the argument ${} of {scope}::{}()", parameter.name, method.name),
                            &arguments[index].value.at,
                        )?
                    {
                        return unsupported(&arguments[index].value.at, format_args!("argument that can fail the type of the parameter ${}", parameter.name));
                    }
                    self.types.learn_parameter(method, parameter, passed)?;
                    values[index].clone()
                }
                (None, Some(default)) if matches!(default.node, Node::New { .. }) => self.expression(default, frame)?,
                (None, Some(default)) => self.constant(default, scope)?,
                (None, None) => return Err(Error::at(&parameter.at, format!("The argument ${} has no value", parameter.name))),
            };
            result.push((parameter.name.clone(), value));
        }

        Ok(Some(result))
    }

    fn nullable_arguments(&self, scope: &str, method: &Function, bound: &[Option<usize>], arguments: &[Argument], frame: &Rc<Frame>) -> Result<Vec<usize>> {
        let mut result = vec![];
        for (parameter, index) in method.parameters.iter().zip(bound) {
            if let (Some(hint), Some(index)) = (&parameter.hint, *index) {
                let passed = self.types.given(&arguments[index].value, &frame.environment)?;
                if passed.nullable && self.accepts(hint, &passed, scope)? == Some(true) && !self.fits(hint, &passed, scope)? {
                    result.push(index);
                }
            }
        }

        Ok(result)
    }

    fn reject_null(&mut self, nullable: &[usize], values: &mut [String], frame: &Rc<Frame>, at: &At) -> Result<()> {
        if nullable.is_empty() {
            return Ok(());
        }
        let mut places = vec![];
        for value in values.iter() {
            let place = self.slot(frame, "argument");
            self.store(&place, value, at)?;
            places.push(place);
        }
        let has_null = nullable.iter().map(|index| format!("{} = Null", self.load(&places[*index]))).collect::<Vec<_>>().join(" \\/ ");
        let (failed, called) = (self.next(frame, at), self.next(frame, at));
        self.branch(&has_null, &failed, &called, &failed, at)?;
        self.raise("TypeError", OPAQUE.into(), frame, at)?;
        self.types.learn_message("TypeError");
        self.jump(&called, &called, at)?;
        for (value, place) in values.iter_mut().zip(&places) {
            *value = self.load(place);
        }

        Ok(())
    }

    pub(crate) fn name_argument(&self, arguments: &[Argument], name: &str, frame: &Frame, at: &At) -> Result<String> {
        match argument(arguments, 0, name) {
            Some(Expr { node: Node::Property { owner, name, .. }, .. })
                if let Some(name) = api::info::type_name(self, &self.types.of(owner, &frame.environment)?, name)? =>
            {
                Ok(name)
            }
            Some(value) => self.project.text(value, frame.environment.constant_scope(value)),
            None => Err(Error::at(at, format!("The argument ${name} has no value"))),
        }
    }

    pub(super) fn bind_values(&self, frame: &Frame, values: &[(String, String)]) {
        let state = self.state();
        let bound = values.iter().map(|(name, value)| match frame.environment.function.refers(name) {
            true => (name.clone(), cell(&state, value)),
            false => (name.clone(), value.clone()),
        });
        frame.bindings.borrow_mut().extend(bound);
    }
}

pub(crate) fn call_parts<'e>(owner: &'e Expr, arguments: &'e [Argument]) -> Vec<&'e Expr> {
    std::iter::once(owner).chain(arguments.iter().map(|argument| &argument.value)).collect()
}
