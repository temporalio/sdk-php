use super::body::Found;
use super::file::{Scan, text};
use crate::dates::names_a_full_date;
use mago_syntax::cst;

#[derive(Clone, Copy)]
pub(super) enum Arguments<'a> {
    List(&'a [cst::Argument<'a>]),
    Array(&'a [cst::ArrayElement<'a>]),
}
impl Arguments<'_> {
    pub(super) fn len(&self) -> usize {
        match self {
            Arguments::List(arguments) => arguments.len(),
            Arguments::Array(items) => items.len(),
        }
    }
}

pub(super) fn argument<'a>(list: Option<Arguments<'a>>, index: usize, name: &[u8]) -> Option<&'a cst::Expression<'a>> {
    match list? {
        Arguments::Array(items) => items.iter().enumerate().find_map(|(i, item)| match item {
            cst::ArrayElement::Value(item) if i == index => Some(item.value.unparenthesized()),
            cst::ArrayElement::KeyValue(item) if matches!(item.key, cst::Expression::Literal(cst::Literal::String(key)) if key.value == Some(name)) => {
                Some(item.value.unparenthesized())
            }
            _ => None,
        }),
        Arguments::List(args) => args.iter().enumerate().find_map(|(i, arg)| match arg {
            cst::Argument::Named(arg) if arg.name.value == name => Some(arg.value.unparenthesized()),
            cst::Argument::Positional(arg) if arg.ellipsis.is_some() => {
                argument(Some(Arguments::Array(arg.value.get_array_like_elements()?)), index.checked_sub(i)?, name)
            }
            cst::Argument::Positional(arg) if i == index => Some(arg.value.unparenthesized()),
            _ => None,
        }),
    }
}

pub(super) fn missing(scan: &Scan, list: Option<Arguments>, index: usize, name: &[u8]) -> bool {
    argument(list, index, name).is_none_or(|value| is_null(scan, value))
}

fn is_null(scan: &Scan, value: &cst::Expression) -> bool {
    matches!(value, cst::Expression::Literal(cst::Literal::Null(_))) || scan.constant(value).is_some_and(|value| value.is_null())
}

pub(super) fn assigned<'a>(value: &'a cst::Expression<'a>, found: &Found<'a>) -> &'a cst::Expression<'a> {
    match value.unparenthesized() {
        cst::Expression::Variable(cst::Variable::Direct(var)) => found.values.get(&text(var.name)).copied().unwrap_or(value),
        value => value,
    }
}

pub(super) fn takes_the_current_time(scan: &Scan, found: &Found, list: Option<Arguments>, parameter: &[u8]) -> bool {
    let Some(value) = argument(list, 0, parameter).map(|value| assigned(value, found)) else { return !has_an_unknown_spread(list) };
    is_null(scan, value) || scan.string(value).is_some_and(|text| !names_a_full_date(&text))
}

pub(super) fn gives_a_date(scan: &Scan, found: &Found, list: Option<Arguments>, parameter: &[u8]) -> bool {
    argument(list, 0, parameter).and_then(|value| scan.string(assigned(value, found))).is_some_and(|text| names_a_full_date(&text))
}

fn has_an_unknown_spread(list: Option<Arguments>) -> bool {
    let is_unknown = |argument: &cst::Argument| matches!(argument, cst::Argument::Positional(item) if item.ellipsis.is_some() && item.value.get_array_like_elements().is_none());
    matches!(list, Some(Arguments::List(items)) if items.iter().any(is_unknown))
}

#[derive(Clone, Default)]
pub(super) struct Supplied {
    pub(super) case: Option<String>,
    pub(super) side_effect: bool,
    pub(super) count: usize,
    pub(super) names: Vec<String>,
}
impl Supplied {
    pub(super) fn from_list(list: Option<Arguments>) -> Self {
        let mut given = Self::default();
        match list {
            Some(Arguments::List(args)) => {
                for arg in args {
                    match arg {
                        cst::Argument::Named(arg) => given.names.push(text(arg.name.value)),
                        cst::Argument::Positional(arg) if arg.ellipsis.is_some() => {
                            if let Some(items) = arg.value.get_array_like_elements() {
                                let spread = Self::from_list(Some(Arguments::Array(items)));
                                given.count += spread.count;
                                given.names.extend(spread.names);
                            }
                        }
                        _ => given.count += 1,
                    }
                }
            }
            Some(Arguments::Array(items)) => {
                for item in items {
                    match item {
                        cst::ArrayElement::Value(_) => given.count += 1,
                        cst::ArrayElement::KeyValue(item) => match item.key {
                            cst::Expression::Literal(cst::Literal::String(key)) => given.names.push(text(key.value.unwrap_or_default())),
                            cst::Expression::Literal(cst::Literal::Integer(_)) => given.count += 1,
                            _ => {}
                        },
                        _ => {}
                    }
                }
            }
            None => {}
        }
        given
    }
}
