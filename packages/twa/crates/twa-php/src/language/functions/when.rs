use super::super::classes::is_a;
use super::super::elements::is_never_empty;
use super::super::number::{integer, text, truth};
use super::super::types::Types;
use super::super::zone;
use super::date;
use super::encoding::is_encoding;
use super::format::{has_local_number, needs_more, needs_other};
use super::stream::{is_memory, is_temporary};
use twa_ir::graph::Constant;
use twa_ir::value::{Atom, Content, Kinds};

const LARGEST_FLOAT: i64 = 1_000_000_000;

#[derive(Clone, Copy, Debug)]
pub enum When {
    Always,
    Missing(usize),
    Given(usize),
    Zero(usize),
    Below(usize, i64),
    Above(usize, i64),
    Flag(usize, i64),
    NoneOf(usize, &'static [i64]),
    False(usize),
    Empty(usize),
    IsNoText(usize),
    NoNumber(usize),
    CanBe(usize, Types),
    OddFloat(usize),
    Both(&'static When, &'static When),
    Reversed(usize, usize),
    NoEncoding(usize),
    RelativeDate(usize),
    RelativeFormat(usize),
    LocalDate(usize),
    LocalFormat(usize),
    ShowsZone(usize),
    OddDate(usize),
    OddModifier(usize),
    OddInterval(usize),
    OddZone(usize),
    NoFormat(usize),
    NeedsMore(usize),
    HasFormat(usize),
    HasLocalNumber(usize),
    AloneNoArray,
    AloneEmpty,
    NoLocale(usize),
    OtherText(usize, &'static str),
    OutsideMemory(usize),
    OfClass(usize, &'static str),
    Surely(&'static When),
}

impl When {
    pub fn is_possible(self, operands: &[Content]) -> bool {
        let absent = Content::constant(Constant::Absent);
        let operand = |position: usize| operands.get(position).unwrap_or(&absent);
        let some_after =
            |position: usize, is_known: fn(&[u8]) -> bool, test: &dyn Fn(&Constant) -> bool| some(&without_start(operand(position), is_known), test);
        let some = |position: usize, test: &dyn Fn(&Constant) -> bool| some(operand(position), test);

        match self {
            Self::Always => true,
            Self::Missing(position) => Types::of(operand(position)).has(Types::NOTHING),
            Self::Given(position) => !Types::of(operand(position)).is_only(Types::ABSENT),
            Self::Zero(position) => some(position, &|constant| integer(constant).is_none_or(|number| number == 0)),
            Self::Below(position, limit) => given(operand(position), &|number| number < limit),
            Self::Above(position, limit) => given(operand(position), &|number| number > limit),
            Self::Flag(position, bits) => given(operand(position), &|number| number & bits != 0),
            Self::NoneOf(position, numbers) => given(operand(position), &|number| !numbers.contains(&number)),
            Self::False(position) => some(position, &|constant| !truth(constant)),
            Self::Empty(position) => some(position, &|constant| matches!(constant, Constant::Null | Constant::Bool(false)) || is_empty_text(constant)),
            Self::IsNoText(position) => !Types::of(operand(position)).is_only(Types::TEXT),
            Self::NoNumber(position) => !Types::of(operand(position)).is_only(Types::ABSENT | Types::NUMBER),
            Self::CanBe(position, types) => Types::of(operand(position)).has(types),
            Self::OddFloat(position) => {
                let floats = operand(position).keep(|part| Types::of(part) == Types::FLOAT);

                !floats.is_nothing() && given(&floats, &|number| number.abs() > LARGEST_FLOAT)
            }
            Self::Both(first, second) => first.is_possible(operands) && second.is_possible(operands),
            Self::Reversed(first, second) => match (largest(operand(first)), smallest(operand(second))) {
                (Some(first), Some(second)) => first > second,
                _ => true,
            },
            Self::NoEncoding(position) => some(position, &|constant| !matches!(constant, Constant::Absent | Constant::Null) && !is_encoding(constant)),
            Self::RelativeDate(position) => some_after(position, zone::starts_with_a_moment, &date::is_relative),
            Self::RelativeFormat(position) => some(position, &|constant| !date::is_whole_format(constant)),
            Self::LocalDate(position) => some_after(position, zone::starts_with_a_moment, &|constant| !zone::is_known_moment(constant)),
            Self::LocalFormat(position) => some(position, &|constant| !zone::is_format_with_zone(constant)),
            Self::ShowsZone(position) => some(position, &zone::is_shown),
            Self::OddDate(position) => some(position, &|constant| !date::is_known_date(constant)),
            Self::OddModifier(position) => some(position, &|constant| !date::is_known_modifier(constant)),
            Self::OddInterval(position) => some(position, &|constant| !date::is_known_interval(constant)),
            Self::OddZone(position) => some(position, &|constant| !date::is_known_zone(constant)),
            Self::NoFormat(position) => needs_other(operand(position)),
            Self::HasFormat(position) => some(position, &|constant| matches!(constant, Constant::Text(text) if text.contains(&b'%'))),
            Self::HasLocalNumber(position) => some(position, &|constant| matches!(constant, Constant::Text(text) if has_local_number(text))),
            Self::AloneNoArray => operands.len() < 2 && !Types::of(operand(0)).is_only(Types::ARRAY),
            Self::AloneEmpty => operands.len() < 2 && !is_never_empty(operand(0)),
            Self::NeedsMore(position) => needs_more(operand(position), operands.len().saturating_sub(position + 1)),
            Self::NoLocale(position) => some(position, &is_nothing),
            Self::OtherText(position, own) => some(position, &|constant| is_other_text(constant, own)),
            Self::OutsideMemory(position) => some_after(position, is_temporary, &|constant| !is_memory(constant)),
            Self::OfClass(position, class) => has_class(operand(position), class),
            Self::Surely(when) => when.is_certain(operands),
        }
    }

    pub fn is_certain(self, operands: &[Content]) -> bool {
        let absent = Content::constant(Constant::Absent);
        let operand = |position: usize| operands.get(position).unwrap_or(&absent);
        let each = |position: usize, test: &dyn Fn(&Constant) -> bool| {
            let content = operand(position);

            !some(content, &|_| false) && content.constants().all(test)
        };

        match self {
            Self::Always => true,
            Self::Missing(position) => Types::of(operand(position)).is_only(Types::NOTHING),
            Self::Given(position) => !Types::of(operand(position)).has(Types::ABSENT),
            Self::CanBe(position, types) => Types::of(operand(position)).is_only(types),
            Self::Both(first, second) => first.is_certain(operands) && second.is_certain(operands),
            Self::False(position) => each(position, &|constant| !truth(constant)),
            Self::RelativeDate(position) => each(position, &date::is_relative),
            Self::RelativeFormat(position) => each(position, &|constant| !date::is_whole_format(constant)),
            Self::HasLocalNumber(position) => each(position, &|constant| matches!(constant, Constant::Text(text) if has_local_number(text))),
            Self::Flag(position, bits) => each(position, &|constant| integer(constant).is_some_and(|number| number & bits != 0)),
            Self::NoneOf(position, numbers) => {
                each(position, &|constant| *constant != Constant::Absent && integer(constant).is_none_or(|number| !numbers.contains(&number)))
            }
            Self::NoLocale(position) => each(position, &is_nothing),
            Self::OtherText(position, own) => each(position, &|constant| is_other_text(constant, own)),
            Self::OutsideMemory(_) | Self::OfClass(..) | Self::Surely(_) => self.is_possible(operands),
            Self::LocalDate(position) => each(position, &|constant| !zone::is_known_moment(constant)),
            Self::LocalFormat(position) => each(position, &|constant| !zone::is_format_with_zone(constant)),
            Self::ShowsZone(position) => each(position, &zone::is_shown),
            _ => false,
        }
    }
}

fn some(content: &Content, test: &dyn Fn(&Constant) -> bool) -> bool {
    content.is_open() || content.array().is_some() || content.atoms().len() != content.constants().count() || content.constants().any(test)
}

fn without_start(content: &Content, is_known: fn(&[u8]) -> bool) -> Content {
    if is_known(content.open_start()) { content.keep(|part| !part.kinds().has(Kinds::TEXT)) } else { content.clone() }
}

fn given(content: &Content, test: &dyn Fn(i64) -> bool) -> bool {
    some(content, &|constant| *constant != Constant::Absent && integer(constant).is_none_or(test))
}

fn largest(content: &Content) -> Option<i64> {
    numbers(content)?.into_iter().max()
}

fn smallest(content: &Content) -> Option<i64> {
    numbers(content)?.into_iter().min()
}

fn numbers(content: &Content) -> Option<Vec<i64>> {
    if some(content, &|constant| integer(constant).is_none()) { None } else { content.constants().map(integer).collect() }
}

fn is_other_text(constant: &Constant, own: &str) -> bool {
    text(constant).is_none_or(|text| text != own.as_bytes())
}

fn is_nothing(constant: &Constant) -> bool {
    matches!(constant, Constant::Absent | Constant::Null) || is_empty_text(constant)
}

fn has_class(content: &Content, class: &str) -> bool {
    let has_atom = content.atoms().iter().any(|atom| matches!(atom, Atom::Object(_, own) if is_a(own, class)));

    has_atom || content.classes().iter().any(|own| is_a(own, class))
}

fn is_empty_text(constant: &Constant) -> bool {
    matches!(constant, Constant::Text(text) if text.is_empty())
}
