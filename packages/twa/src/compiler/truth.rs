use super::comparison::{comparison, is_constant};
use super::guesses::Question;
use super::{Compiler, NULL, OPAQUE};
use crate::api::getters;
use crate::ast::{At, Expr, Function, Node, Operator};
use crate::error::{Error, Result};
use crate::library::LIBRARY_FILE;
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, single_return};
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn truth(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Result<String> {
        let value = self.expression(expression, frame)?;

        self.truth_of(expression, value, frame)
    }

    pub(super) fn truth_of(&mut self, expression: &Expr, value: String, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.expression_type(expression, &frame.environment)?;

        Ok(match kind.kind {
            Kind::Bool if kind.nullable => format!("({value} = TRUE)"),
            Kind::Bool => value,
            Kind::Int => format!("({value} \\notin {{0, Null}})"),
            Kind::String => format!("({value} \\notin {{\"\", \"0\", Null}})"),
            Kind::Array => format!("({value} \\notin {{<<>>, Null}})"),
            Kind::Null => tla::boolean(false).into(),
            Kind::Object
            | Kind::Enum
            | Kind::Throwable
            | Kind::Promise
            | Kind::Scope
            | Kind::Closure
            | Kind::Deferred
            | Kind::Child
            | Kind::External
            | Kind::NexusHandle => {
                format!("({value} /= Null)")
            }
            Kind::Mixed => format!("Truth({value})"),
            Kind::Opaque => {
                let callback = self.called_function(expression, frame)?;
                let asked = callback.as_deref().and_then(single_return).unwrap_or(expression);
                let normal = self.normal_answer(expression, frame);
                return self.guess(&Question { text: self.source_text(asked), parts: vec![expression], normal, lasts: true }, frame, &asked.at);
            }
            other => return Err(Error::at(&expression.at, format!("The condition uses the type {other}"))),
        })
    }

    pub(super) fn normal_answer(&mut self, condition: &Expr, frame: &Rc<Frame>) -> Option<String> {
        match &condition.node {
            Node::Function { name, fallback, arguments } if fallback.as_deref().unwrap_or(name) == "is_null" => {
                comparison(Operator::Identical, &self.normal_value(&arguments.first()?.value, frame)?, NULL)
            }
            Node::Binary(operator, left, right) if *operator != Operator::Coalesce => {
                let (operator, value, other) = if is_constant(left) { (mirrored(*operator), right, left) } else { (*operator, left, right) };
                comparison(operator, &self.normal_value(value, frame)?, &self.known_operand(other, frame)?)
            }
            _ => Some(format!("KnownTruth({})", self.normal_value(condition, frame)?)),
        }
    }

    pub(super) fn normal_value(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Option<String> {
        let value = match &expression.node {
            Node::Binary(Operator::Coalesce, left, right) => return self.coalesced(left, right, frame),
            Node::Variable(_) | Node::Property { .. } => self.attempt(frame, &mut |compiler| compiler.quiet(expression, frame))?,
            node if getters::is_read(node) => self.attempt(frame, &mut |compiler| compiler.expression(expression, frame))?,
            Node::Index { array, key: Some(key) } => self.known_element(array, key, frame)?,
            Node::Function { name, fallback, arguments } if fallback.as_deref().unwrap_or(name) == "count" => self.known_count(arguments, frame)?,
            _ if is_constant(expression) => self.attempt(frame, &mut |compiler| compiler.expression(expression, frame))?,
            _ => return None,
        };

        Some(value).filter(|value| value != OPAQUE)
    }

    pub(super) fn coalesced(&mut self, left: &Expr, right: &Expr, frame: &Rc<Frame>) -> Option<String> {
        let (left, right) = (self.normal_value(left, frame)?, self.normal_value(right, frame)?);

        Some(format!("(IF {left} /= Null THEN {left} ELSE {right})"))
    }

    pub(super) fn operand_text(&self, expression: &Expr) -> String {
        let text = self.source_text(expression);
        let is_whole = is_constant(expression)
            || matches!(expression.node, Node::Variable(_) | Node::Property { .. } | Node::Index { .. } | Node::Method { .. } | Node::Function { .. });

        if is_whole { text } else { format!("({text})") }
    }

    pub(crate) fn source_text(&self, expression: &Expr) -> String {
        if let Node::Binary(Operator::Identical, left, _) = &expression.node
            && left.at.span == expression.at.span
        {
            return format!("{} === null", self.source_text(left));
        }
        let at = self.shown(&expression.at);
        let source = std::fs::read(self.project.directory.join(&*at.file)).unwrap_or_default();
        let span = at.span.start as usize..at.span.end as usize;

        without_line_breaks(&String::from_utf8_lossy(source.get(span).unwrap_or_default()))
    }

    pub(super) fn shown<'p>(&'p self, at: &'p At) -> &'p At {
        self.library_call.as_ref().filter(|_| &*at.file == LIBRARY_FILE).unwrap_or(at)
    }

    fn called_function(&self, expression: &Expr, frame: &Rc<Frame>) -> Result<Option<Rc<Function>>> {
        let Node::Invoke { callee, .. } = &expression.node else { return Ok(None) };

        Ok(self.types.of(callee, &frame.environment)?.closure().filter(|_| &*expression.at.file == LIBRARY_FILE).map(|closure| closure.function.clone()))
    }
}

fn without_line_breaks(source: &str) -> String {
    if ["/*", "//", "#", "<<<"].iter().any(|start| source.contains(start)) {
        return source.into();
    }
    let mut text = String::new();
    let mut quote = None;
    let mut symbols = source.chars();
    while let Some(symbol) = symbols.next() {
        match quote {
            None if symbol.is_whitespace() => {
                if !text.ends_with(' ') {
                    text.push(' ');
                }
                continue;
            }
            None if matches!(symbol, '\'' | '"') => quote = Some(symbol),
            Some(end) if symbol == end => quote = None,
            _ => {}
        }
        text.push(symbol);
        if quote.is_some() && symbol == '\\' {
            text.extend(symbols.next());
        }
    }

    text
}

pub(super) fn mirrored(operator: Operator) -> Operator {
    match operator {
        Operator::Less => Operator::Greater,
        Operator::LessOrEqual => Operator::GreaterOrEqual,
        Operator::Greater => Operator::Less,
        Operator::GreaterOrEqual => Operator::LessOrEqual,
        other => other,
    }
}
