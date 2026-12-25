use super::super::Builder;
use super::super::form::{Form, form};
use super::super::place::has_null_safe;
use super::scope::plain;
use mago_syntax::cst::{ArrayElement, Call, Expression};
use twa_ir::graph::Line;

const COMPILED: [&str; 20] = [
    "strlen",
    "is_null",
    "is_bool",
    "is_int",
    "is_float",
    "is_string",
    "is_array",
    "is_object",
    "defined",
    "call_user_func_array",
    "call_user_func",
    "in_array",
    "count",
    "get_class",
    "get_called_class",
    "gettype",
    "func_num_args",
    "func_get_args",
    "array_slice",
    "array_key_exists",
];

pub enum Root {
    Place,
    Built,
    Temporary,
}

fn is_compiled(call: &Call) -> bool {
    let Call::Function(call) = call else { return false };
    let Form::Name(name) = form(call.function) else { return false };
    let bare = String::from_utf8_lossy(name.value().strip_prefix(b"\\").unwrap_or(name.value())).to_ascii_lowercase();

    COMPILED.contains(&&*bare)
}

pub fn root(expression: &Expression) -> Root {
    match form(expression) {
        Form::Element(access) => root(access.array),
        Form::Append(append) => root(append.array),
        Form::Property(access) => root(access.object),
        Form::Variable(_) | Form::StaticProperty(_) | Form::NullSafeProperty => Root::Place,
        Form::Call => match plain(expression) {
            Expression::Call(call) if is_compiled(call) => Root::Built,
            _ => Root::Place,
        },
        Form::List(_) | Form::Reference(_) | Form::Name(_) | Form::Scope | Form::Late | Form::Parent | Form::Value => Root::Temporary,
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Style {
    Short,
    Long,
    List,
}

fn style(expression: &Expression) -> Option<Style> {
    match plain(expression) {
        Expression::Array(_) => Some(Style::Short),
        Expression::LegacyArray(_) => Some(Style::Long),
        Expression::List(_) => Some(Style::List),
        _ => None,
    }
}

impl Builder<'_, '_> {
    pub fn check_writable(&self, expression: &Expression, line: Line) {
        let message = match form(expression) {
            Form::Call => match plain(expression) {
                Expression::Call(Call::Function(_)) => "Can't use function return value in write context",
                _ => "Can't use method return value in write context",
            },
            _ if has_null_safe(expression) => "Can't use nullsafe operator in write context",
            Form::Value => return self.unit.unknown(line, "PHP does not accept a write to this expression"),
            _ => match root(expression) {
                Root::Temporary => "Cannot use temporary expression in write context",
                Root::Built => "Cannot use result of built-in function in write context",
                Root::Place => return,
            },
        };
        self.unit.fatal(line, message);
    }

    pub fn check_referable(&self, expression: &Expression, line: Line) {
        if has_null_safe(expression) {
            self.unit.fatal(line, "Cannot take reference of a nullsafe chain");
        }
        match root(expression) {
            Root::Built => self.unit.fatal(line, "Cannot use result of built-in function in write context"),
            Root::Temporary if matches!(form(expression), Form::Value) => self.unit.unknown(line, "PHP does not accept a reference to this expression"),
            Root::Temporary => self.unit.fatal(line, "Cannot use temporary expression in write context"),
            Root::Place => {}
        }
    }

    pub fn check_list_style(&self, list: &Expression, line: Line) {
        if style(list) == Some(Style::Long) {
            self.unit.fatal(line, "Cannot assign to array(), use [] instead");
        }
        self.check_list(list);
    }

    pub fn check_list(&self, list: &Expression) {
        let (Form::List(elements), Some(outer)) = (form(list), style(list)) else { return };
        for element in elements {
            let value = match element {
                ArrayElement::KeyValue(element) => element.value,
                ArrayElement::Value(element) => element.value,
                ArrayElement::Variadic(_) | ArrayElement::Missing(_) => continue,
            };
            let target = if let Form::Reference(target) = form(value) { target } else { value };
            let line = self.unit.line(target);
            match style(target) {
                Some(Style::Long) => self.unit.fatal(line, "Cannot assign to array(), use [] instead"),
                Some(inner) if inner != outer => self.unit.fatal(line, "Cannot mix [] and list()"),
                Some(_) => self.check_list(target),
                None if !matches!(form(target), Form::Call) && !self.is_place(target) => {
                    self.unit.fatal(line, "Assignments can only happen to writable values");
                }
                None => {}
            }
        }
    }
}
