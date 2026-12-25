use super::super::types::Types;
use twa_ir::effect::{Effect, Outcome, Read, Throws};

const ABSENT: &str = "Error";

pub fn absent() -> Effect {
    Effect { throws: Throws::Classes(vec![ABSENT.into()]), returns: false, ..Effect::pure(Types::NONE.content()) }
}

pub fn joined(first: Effect, second: Effect) -> Effect {
    let is_uncertain = |read: &Read| {
        let is_certain = |effect: &Effect| effect.reads.contains(read) && !effect.can_read.contains(read);

        !is_certain(&first) || !is_certain(&second)
    };
    let reads = all_of(&first.reads, &second.reads);
    let can_read: Vec<_> = reads.iter().filter(|read| is_uncertain(read)).copied().collect();
    let (Outcome::Value(mut result), Outcome::Value(other)) = (first.result, second.result) else {
        return Effect::unknown(Types::MIXED.content());
    };
    result.join(&other, &mut vec![]);

    Effect {
        result: Outcome::Value(result),
        writes: first.writes.max(second.writes),
        throws: any_of(first.throws, second.throws),
        calls: first.calls || second.calls,
        sends: first.sends.or(second.sends),
        reads,
        can_read,
        returns: first.returns || second.returns,
        is_assumed: first.is_assumed || second.is_assumed,
    }
}

fn all_of(first: &[Read], second: &[Read]) -> Vec<Read> {
    first.iter().chain(second.iter().filter(|read| !first.contains(read))).copied().collect()
}

fn any_of(first: Throws, second: Throws) -> Throws {
    match (first, second) {
        (Throws::Nothing, throws) | (throws, Throws::Nothing) => throws,
        (Throws::Classes(mut first), Throws::Classes(second)) => {
            first.extend(second);
            first.sort();
            first.dedup();

            Throws::Classes(first)
        }
        _ => Throws::Any,
    }
}
