use super::comparison::comparison;
use super::entry::agreed;
use super::guesses::Question;
use super::items::unique;
use super::{Compiler, FORGOTTEN_BY_CONDITIONS, NULL, unsupported};
use crate::api::failures::{self};
use crate::ast::{Argument, At, Expr, Function, Hint, Kind as StatementKind, Node, Operator, Statement};
use crate::error::{Error, Nesting, Result};
use crate::routine::{Frame, Link};
use crate::tla;
use crate::types::Kind;
use std::collections::HashMap;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn pure_method(
        &mut self,
        class: &str,
        method: &Rc<Function>,
        owner: &str,
        arguments: &[Argument],
        frame: &Rc<Frame>,
        at: &At,
    ) -> Result<String> {
        if frame.runs(method) {
            return unsupported(at, "recursion");
        }
        let environment = self.types.call(class, method, arguments, &frame.environment)?;
        let Some(values) = self.arguments(&environment.scope, method, arguments, frame, at)? else { return Ok(NULL.into()) };
        if method.parameters.iter().any(|parameter| parameter.promoted) {
            self.writable(at)?;
        }
        let called = Frame::new(environment, frame.routine, Link::Call, Some(frame.clone()));
        called.bindings.borrow_mut().extend(values);
        called.bindings.borrow_mut().insert("this".into(), owner.into());

        self.pure_body(&method.body, &[], &Rc::new(called))
    }

    pub(super) fn pure_body(&mut self, statements: &[Statement], following: &[Statement], frame: &Rc<Frame>) -> Result<String> {
        let Some((statement, rest)) = statements.split_first() else {
            return if following.is_empty() { self.pure_return(None, frame, &frame.environment.function.at) } else { self.pure_body(following, &[], frame) };
        };
        let Some(_nesting) = Nesting::enter() else { return Err(Error::nested(&statement.at)) };
        match &statement.kind {
            StatementKind::Return(value) => self.pure_return(value.as_ref(), frame, &statement.at),
            StatementKind::Nothing => self.pure_body(rest, following, frame),
            StatementKind::Expression(value) => {
                self.expression(value, frame)?;
                self.pure_body(rest, following, frame)
            }
            StatementKind::If { clauses, otherwise }
                if clauses.len() == 1
                    && let Some(truth) = self.types.absent_test(&clauses[0].0, &frame.environment)? =>
            {
                let body = if truth { &clauses[0].1 } else { otherwise };
                self.pure_body(&[body.as_slice(), rest].concat(), following, frame)
            }
            StatementKind::If { clauses, otherwise } if clauses.len() == 1 && !has_return(statement) => {
                let (condition, body) = &clauses[0];
                let condition = self.truth(condition, frame)?;
                let then = Rc::new((**frame).clone());
                self.pure_body(body, &[], &then)?;
                let other = Rc::new((**frame).clone());
                self.pure_body(otherwise, &[], &other)?;
                let (then, other) = (then.bindings.borrow(), other.bindings.borrow());
                let mut names: Vec<_> = then.keys().filter(|name| other.contains_key(*name)).collect();
                names.sort();
                let mut definitions = vec![];
                let mut merged = HashMap::new();
                for name in names {
                    let (value, alternative) = (&then[name], &other[name]);
                    if value == alternative {
                        merged.insert(name.clone(), value.clone());
                        continue;
                    }
                    let local = self.fresh("local");
                    definitions.push(format!("{local} == IF {condition} THEN {value} ELSE {alternative}"));
                    merged.insert(name.clone(), local);
                }
                *frame.bindings.borrow_mut() = merged;
                let rest = self.pure_body(rest, following, frame)?;
                Ok(definitions.iter().rfold(rest, |body, definition| format!("(LET {definition} IN {body})")))
            }
            StatementKind::If { clauses, otherwise } if clauses.len() == 1 => {
                let (condition, body) = &clauses[0];
                let condition = self.truth(condition, frame)?;
                let following = [rest, following].concat();
                let then = self.pure_body(body, &following, &Rc::new((**frame).clone()))?;
                let otherwise = self.pure_body(otherwise, &following, &Rc::new((**frame).clone()))?;
                Ok(format!("(IF {condition} THEN {then} ELSE {otherwise})"))
            }
            StatementKind::Block(body) => self.pure_body(body, &[rest, following].concat(), frame),
            _ => unsupported(&statement.at, "statement in a condition"),
        }
    }

    pub(super) fn pure_return(&mut self, value: Option<&Expr>, frame: &Rc<Frame>, at: &At) -> Result<String> {
        let function = frame.environment.function.clone();
        let result = value.map_or_else(|| Ok(NULL.into()), |value| self.expression(value, frame));
        let has_unknown_items = std::mem::take(&mut self.has_unknown_items);
        if let Some(value) = value.filter(|_| self.decides && frame.link == Link::Condition)
            && let kind = self.types.of(value, &frame.environment)?
            && (kind.kind == Kind::Opaque || has_unknown_items)
        {
            let is_bool = kind.kind == Kind::Bool || matches!(&function.result, Some(Hint::Name(name)) if name == "bool");
            let normal = if has_unknown_items { None } else { self.normal_answer(value, frame) };
            let question = Question { text: self.source_text(value), parts: vec![value], normal, lasts: !has_unknown_items };
            let truth = self.guess(&question, frame, &value.at)?;
            return Ok(match kind.class.as_deref() {
                Some("bool" | "true") => truth,
                _ if is_bool => truth,
                None if kind.kind == Kind::Array => format!("(~closure.first /\\ {truth})"),
                None | Some("mixed") => {
                    let normal = self.normal_value(value, frame).and_then(|value| comparison(Operator::Identical, &value, tla::boolean(true)));
                    let text = format!("{} === true", self.operand_text(value));
                    let exact = self.guess(&Question { text, parts: vec![value], normal, lasts: true }, frame, &value.at)?;
                    format!("({truth} /\\ (closure.first => {exact}))")
                }
                Some(_) => format!("(~closure.first /\\ {truth})"),
            });
        }
        let result = result?;
        let Some(hint) = function.result.as_ref().filter(|hint| !matches!(hint, Hint::Name(name) if name == "void")) else {
            return Ok(result);
        };
        if let Some(value) = value
            && self.fits(hint, &self.expression_type(value, &frame.environment)?, &frame.environment.scope)?
        {
            return Ok(result);
        }

        unsupported(at, "return of a value that can fail the return type in a condition")
    }

    pub(super) fn pure_closure(&mut self, expression: &Expr, frame: &Rc<Frame>, callback: bool) -> Result<String> {
        let at = &expression.at;
        let Node::Closure(function) = &expression.node else {
            return Err(Error::at(at, "The condition must be a closure literal"));
        };
        self.writable(at)?;
        let environment = frame.environment.child(function);
        let label = format!("{}_condition", self.label(&environment, at));
        let name = unique(&label, |name| self.conditions.contains_key(name));

        let condition = Frame::new(environment, frame.routine, Link::Condition, Some(frame.clone()));
        let mut captured = vec![];
        for variable in self.captures(function, Some(frame))? {
            let value = self.captured(&variable, function, frame, at)?;
            captured.push((variable, value));
        }

        if callback && let Some(parameter) = function.parameters.first() {
            let gives_object = self.types.declared(parameter.hint.as_ref())?.kind == Kind::Object;
            let argument = if gives_object { "Created(closure.argument)" } else { "closure.argument" };
            condition.bindings.borrow_mut().insert(parameter.name.clone(), argument.into());
        }
        let block = self.block.take();
        let given: Vec<_> = captured.iter().map(|(name, _)| (name.clone(), format!("closure.vars.{}", tla::identifier(name)))).collect();
        self.bind_values(&condition, &given);
        self.pure = true;
        let outer = (self.guesses.replace(vec![]), std::mem::replace(&mut self.decides, !callback));
        let unproven = self.unproven.len();
        let calls = self.calls.len();
        let outer_condition = self.types.in_condition.replace(!callback);
        let test = self.pure_body(&function.body, &[], &Rc::new(condition));
        let guesses = std::mem::replace(&mut self.guesses, outer.0).unwrap_or_default();
        self.decides = outer.1;
        self.types.in_condition.set(outer_condition);
        self.pure = false;
        self.block = block;
        for (place, _) in &mut self.unproven[unproven..] {
            place.clone_from(&self.block);
        }
        self.conditions.insert(name.clone(), agreed("Decided", test?, guesses.len(), "closure.given"));
        let mut closure = vec![("pc", tla::string(&name)), ("up", "c".into()), ("vars", tla::fields(&captured))];
        closure.extend(failures::reads(self, &name));
        if !guesses.is_empty() {
            self.chooses = true;
            closure.push(("guesses", tla::sequence(guesses.into_iter().map(|guess| guess.text))));
            closure.push(("first", tla::boolean(false).into()));
        }
        if self.calls.len() > calls {
            closure.push(("forgets", FORGOTTEN_BY_CONDITIONS.into()));
        }

        Ok(tla::record(&closure))
    }
}

fn has_return(statement: &Statement) -> bool {
    let mut found = false;
    statement.walk(&mut |inner| found |= matches!(inner.kind, StatementKind::Return(_)));
    found
}
