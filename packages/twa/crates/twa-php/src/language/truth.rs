use super::elements::{exact_count, is_never_empty};
use super::number::truth;
use super::types::Types;
use twa_ir::value::{Atom, Content};

pub fn truths(content: &Content) -> Types {
    let possible = |truth: Types| if content.keep(|part| of_part(part).has(truth)).is_nothing() { Types::NONE } else { truth };

    possible(Types::TRUE) | possible(Types::FALSE)
}

fn of_part(part: &Content) -> Types {
    if let Some(Atom::Constant(constant)) = part.single() {
        return if truth(constant) { Types::TRUE } else { Types::FALSE };
    }
    if Types::of(part).is_only(Types::CLOSURE) || is_never_empty(part) {
        return Types::TRUE;
    }

    if exact_count(part) == Some(0) { Types::FALSE } else { Types::BOOL }
}

pub fn opposite(truths: Types) -> Types {
    match truths {
        Types::TRUE => Types::FALSE,
        Types::FALSE => Types::TRUE,
        both => both,
    }
}
