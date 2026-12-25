use super::{Compiler, NULL, OPAQUE, unsupported};
use crate::api::{self};
use crate::ast::{Argument, At, Class, Expr, Node};
use crate::error::Result;
use crate::library::LIBRARY;
use crate::library::LIBRARY_FILE;
use crate::php::is_php_data;
use crate::project::short_name;
use crate::routine::Frame;
use crate::tla;
use crate::types::Kind;
use crate::types::{PROMISE, Type, WORKFLOW, is_relative, is_replaying};
use serde_json::Value;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn static_method(
        &mut self,
        class: &str,
        name: &str,
        arguments: &[Argument],
        expression: &Expr,
        kind: &Type,
        frame: &Rc<Frame>,
    ) -> Result<String> {
        let at = &expression.at;
        if let Some(cases) = self.types.enum_cases(at, class, name, &frame.environment)? {
            return self.expression(&cases, frame);
        }
        if let (Some(found), [argument]) = (self.types.enum_lookup(class, name, &frame.environment)?, arguments) {
            return self.enum_case(&found, &argument.value, name.eq_ignore_ascii_case("tryFrom"), frame, at);
        }
        if (class, name) == ("DateInterval", "createFromDateString") {
            return self.opaque(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame);
        }
        if class == LIBRARY {
            let outer = self.library_call.clone();
            self.library_call.get_or_insert_with(|| at.clone());
            let value = self.library(name, arguments, frame, at).map_err(|error| error.outside(LIBRARY_FILE, at));
            self.library_call = outer;
            return value;
        }
        if is_replaying(&expression.node) {
            self.assume_first_run(expression);
        }
        match class {
            PROMISE if name == "map" => api::promises::map(self, arguments, frame, at),
            PROMISE if name == "reduce" => api::promises::reduce(self, arguments, frame, at),
            PROMISE => self.combinator(name, arguments, frame, at),
            WORKFLOW => self.workflow_method(name, arguments, kind, frame, at),
            _ if self.is_foreign(class, frame)? && (is_php_data(class) && kind.is_untyped() || self.project.has_no_source(class)?) => {
                self.foreign_call(&format!("{}::{name}", short_name(class)), class, arguments, frame)
            }
            _ if self.is_foreign(class, frame)? && !self.project.is_own(class) => {
                if self.types.is_unknown(kind)? {
                    return Err(self.unknown_call(at, expression, frame)?);
                }
                self.passed_to_unknown_code(&arguments.iter().map(|argument| &argument.value).collect::<Vec<_>>(), frame)
            }
            _ if self.is_foreign(class, frame)? => {
                let method = self.project.static_method(at, &frame.environment.scope, class, name)?;
                let value = self.method_call(class, &method, NULL.into(), arguments, frame, at)?;
                Ok(if kind.is_opaque() { OPAQUE.into() } else { value })
            }
            _ => {
                let owner = self.read("this", frame, at)?;
                let method = self.project.static_method(at, &frame.environment.scope, &self.types.static_class(class, &frame.environment)?, name)?;
                let class = self.types.late_class(class, &method, &frame.environment)?;
                self.method_call(&class, &method, owner, arguments, frame, at)
            }
        }
    }

    fn enum_case(&mut self, found: &Class, value: &Expr, gives_null: bool, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let given = self.types.of(value, &frame.environment)?;
        let mut text = self.expression(value, frame)?;
        if given.is_opaque() {
            if !gives_null {
                let call = format!("{}::from()", short_name(&found.name));
                self.assume_safe(&format!("the argument of {call}"), "a case has this value", &call, at);
            }
            return Ok(OPAQUE.into());
        }
        let mut cases = vec![];
        let mut values = vec![];
        for constant in found.constants.iter().filter(|constant| constant.is_case) {
            let case = Expr { at: at.clone(), node: Node::ClassConstant { class: found.name.clone(), name: constant.name.clone() } };
            let Some(backing) = &constant.value else { continue };
            let backing = self.project.evaluate(backing, &found.name)?;
            if crate::types::of_value(&backing).kind != given.kind {
                return unsupported(&value.at, format_args!("argument of the type {} of from() or tryFrom()", self.type_name(&given)));
            }
            cases.push((tla::literal(&backing), self.expression(&case, frame)?));
            values.push(backing);
        }
        if let Some(name) = self.types.operation_name(value, &frame.environment)? {
            let known = self.backing_values.entry(name).or_default();
            known.values.extend(values);
            known.others |= gives_null;
        }
        if given.nullable {
            let call = format!("{}::{}()", found.name, if gives_null { "tryFrom" } else { "from" });
            let declared = if given.kind == Kind::Int { "int" } else { "string" };
            let message = format!("{call}: Argument #1 ($value) must be of type {declared}, null given");
            text = self.without_null(&text, &message, frame, &value.at)?;
        }
        if !gives_null {
            if self.pure {
                return unsupported(at, "from() of an enum in a condition");
            }
            let place = self.slot(frame, "value");
            self.store(&place, &text, at)?;
            text = self.load(&place);
            let known: Vec<String> = cases.iter().map(|(backing, _)| backing.clone()).collect();
            let (passed, failed) = (self.next(frame, at), self.next(frame, at));
            self.branch(&format!("{text} \\in {{{}}}", known.join(", ")), &passed, &failed, &failed, at)?;
            self.raise("ValueError", OPAQUE.into(), frame, at)?;
            self.types.learn_message("ValueError");
            self.jump(&passed, &passed, at)?;
            text = self.load(&place);
        }

        Ok(cases.iter().rfold(NULL.to_string(), |rest, (backing, case)| format!("(IF {text} = {backing} THEN {case} ELSE {rest})")))
    }

    pub(super) fn case(&self, class: &str, value: &Value) -> Result<Option<Value>> {
        let Value::Object(fields) = value else {
            return Ok(None);
        };
        let matches = |case: &Value| match fields.get("value") {
            Some(given) if given.is_string() || given.is_i64() => case.get("value") == Some(given),
            _ => fields.get("name").is_some_and(Value::is_string) && case.get("name") == fields.get("name"),
        };
        Ok(self.project.cases(class)?.into_iter().find(matches))
    }

    pub(super) fn is_foreign(&self, class: &str, frame: &Frame) -> Result<bool> {
        Ok(!is_relative(class) && !self.project.is_a(&frame.environment.class, class)?)
    }
}
