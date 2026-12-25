use super::At;
use super::Compiler;
use super::Expr;
use super::Frame;
use super::Rc;
use super::Result;
use super::Type;
use crate::ast::expression::Argument;
use crate::ast::expression::Node;
use crate::php::Takes;
use crate::tla;
use crate::types::kind::Kind;

impl Compiler<'_> {
    pub(super) fn safe_function(&mut self, name: &str, takes: &[Takes], arguments: &[Argument], frame: &Rc<Frame>, at: &At) -> Result<String> {
        for (position, argument) in arguments.iter().enumerate() {
            if takes.get(position).is_some_and(|takes| *takes != Takes::Any) || name == "sprintf" {
                self.takes_unknown_text(&argument.value, frame)?;
            }
        }
        let values: Vec<&Expr> = arguments.iter().map(|argument| &argument.value).collect();
        let given = arguments.len();
        if name == "sprintf"
            && let Some(count) = self.types.count_of_format_values(arguments, &frame.environment).filter(|count| *count >= given)
        {
            self.operands(&values, frame)?;
            let message = format!("{} arguments are required, {given} given", count + 1);
            return self.raise("ArgumentCountError", tla::string(&message), frame, at);
        }

        self.opaque(&values, frame)
    }

    pub(super) fn fits_takes(&self, name: &str, takes: &[Takes], arguments: &[Argument], frame: &Rc<Frame>) -> Result<bool> {
        let is_format = name == "sprintf";
        let mut fits = is_format && self.types.count_of_format_values(arguments, &frame.environment).is_some() || !is_format && arguments.len() <= takes.len();
        for (position, argument) in arguments.iter().enumerate() {
            let kind = self.types.of(&argument.value, &frame.environment)?;
            let takes = takes.get(position).copied().unwrap_or(Takes::Any);
            fits &= accepts(takes, &kind, &argument.value) && !(is_format && kind.is(&[Kind::Enum, Kind::Closure]));
        }

        Ok(fits)
    }
}

fn accepts(takes: Takes, kind: &Type, value: &Expr) -> bool {
    let is_given = |wanted: Kind| !kind.nullable && (kind.kind == wanted || kind.kind == Kind::Opaque && kind.class.as_deref() == Some(&wanted.to_string()));
    let is_text = |element: &Type| element.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null, Kind::Mixed, Kind::Never, Kind::Opaque]);
    match takes {
        Takes::Any => true,
        Takes::Positive => matches!(value.node, Node::Int(1..)),
        Takes::Text | Takes::Format => is_given(Kind::String),
        Takes::Key => kind.is(&[Kind::Int, Kind::String, Kind::Bool, Kind::Null]) || is_given(Kind::Int) || is_given(Kind::String),
        Takes::List => is_given(Kind::Array),
        Takes::Texts => is_given(Kind::Array) && kind.element.as_deref().is_none_or(is_text),
        Takes::Integer => is_given(Kind::Int),
    }
}
