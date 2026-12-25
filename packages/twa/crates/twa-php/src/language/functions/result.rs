use super::super::elements::{array_of, exact_count, is_never_empty, items};
use super::super::types::Types;
use super::declared::Declared;
use super::fact::Gives;
use twa_ir::graph::Constant;
use twa_ir::value::{Atom, Content};

const VALUE: u8 = b'%';

pub struct Given<'a> {
    pub receiver: Option<&'a Content>,
    pub arguments: &'a [Content],
}

impl Given<'_> {
    fn argument(&self, position: usize) -> Content {
        self.arguments.get(position).cloned().unwrap_or_default()
    }
}

pub fn content(gives: Gives, declared: &Declared, given: &Given) -> Content {
    match gives {
        Gives::Declared => declared.content(),
        Gives::Types(types) => types.content(),
        Gives::ArrayOf(types) => some(array_of(&types.content()), declared),
        Gives::ArrayOrOld(types, position) => {
            let old = given.argument(position);
            let absent = if Types::of(&old).is_only(Types::ABSENT) { Types::NULL } else { Types::NONE };

            joined([array_of(&types.content()), old.without(&Constant::Absent), absent.content()])
        }
        Gives::ItemsOf(positions) => some(array_of(&joined(positions.iter().map(|position| items(&given.argument(*position))))), declared),
        Gives::ItemsOfAll => array_of(&joined(given.arguments.iter().map(items))),
        Gives::ItemsAnd(array, first) => array_of(&joined([items(&given.argument(array))].into_iter().chain(given.arguments.iter().skip(first).cloned()))),
        Gives::ItemOf(position, empty) => {
            let array = given.argument(position);
            let empty = if is_never_empty(&array) { Types::NONE } else { empty };

            joined([items(&array), empty.content()])
        }
        Gives::CurrentOf(position) => joined([items(&given.argument(position)), Types::FALSE.content()]),
        Gives::GroupsOf(position) => array_of(&array_of(&items(&given.argument(position)))),
        Gives::ArrayOfOperand(position) => array_of(&given.argument(position)),
        Gives::ItemOfAll => match given.arguments {
            [only] => items(only),
            all => joined(all.iter().cloned()),
        },
        Gives::CountOf(position) => match exact_count(&given.argument(position)) {
            Some(count) if given.arguments.len() == 1 => Content::constant(Constant::Int(count)),
            _ => Types::INT.content(),
        },
        Gives::ArgumentOr(position, types) => joined([given.argument(position), types.content()]),
        Gives::IsOf(types) => is_of(types, Types::of(&given.argument(0))),
        Gives::Formatted => Content::text_after(&before_values(&given.argument(0))),
        Gives::Receiver => given.receiver.cloned().unwrap_or_default(),
        Gives::ReceiverOrDeclared => joined([given.receiver.cloned().unwrap_or_default(), declared.content()]),
    }
}

fn some(array: Content, declared: &Declared) -> Content {
    joined([array, declared.types.without(Types::ARRAY).content()])
}

fn joined(contents: impl IntoIterator<Item = Content>) -> Content {
    let mut all = Content::default();
    for content in contents {
        all.join(&content, &mut vec![]);
    }

    all
}

fn before_values(format: &Content) -> Content {
    match format.single() {
        Some(Atom::Constant(Constant::Text(text))) => {
            let start = text.split(|symbol| *symbol == VALUE).next().unwrap_or_default();

            Content::constant(Constant::Text(start.into()))
        }
        _ => Types::TEXT.content(),
    }
}

fn is_of(types: Types, own: Types) -> Content {
    if own.is_empty() || !own.is_only(types) && own.has(types) {
        return Content::bool();
    }

    Content::constant(Constant::Bool(own.is_only(types)))
}
