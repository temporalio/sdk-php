use super::Bind;
use super::target::functions;
use crate::declaration::Attribute;
use crate::language::{Mode, Operator, Types};
use twa_ir::graph::{Argument, FunctionId, Instruction, Key, Link, Nothing, Operand, Place, Row};
use twa_ir::value::{Atom, Content};
use twa_ir::values::Facts;

const DEPRECATED: &str = "Deprecated";

impl Bind<'_> {
    pub(super) fn warns(&self, instruction: &Instruction<Nothing>, facts: &Facts<'_>) -> bool {
        match instruction {
            Instruction::Load(place, row) => is_loud(row) && self.warns_at_a_read(place, facts) || has_wrong_key(place, facts),
            Instruction::Store(place, _) | Instruction::Refer(place) | Instruction::Bind(place, _) => self.warns_at_a_write(place, facts),
            Instruction::Unset(place) => has_wrong_key(place, facts),
            Instruction::Compute(row, operands) => {
                let types = operands.iter().fold(Types::NONE, |all, operand| all | types(facts.value(operand).content));

                Operator::of(row).is_none_or(|operator| can_warn(operator, types))
            }
            Instruction::Call(target, arguments) => {
                self.is_deprecated(&facts.value(target).content) || arguments.iter().any(|argument| can_be_converted(argument, facts))
            }
            Instruction::New(_) | Instruction::Unknown { .. } => false,
            Instruction::Late(late) => match *late {},
        }
    }

    fn is_deprecated(&self, target: &Content) -> bool {
        let is_named = |function: FunctionId| {
            let known = self.place_of(function).signature;

            known.is_some_and(|known| has_deprecation(&known.attributes))
        };

        functions(target).into_iter().any(is_named)
    }

    fn warns_at_a_read(&self, place: &Place<Nothing>, facts: &Facts<'_>) -> bool {
        let is_wrong = |(position, link): (usize, &Link)| {
            let owner = content_before(position, place, facts);
            match link {
                Link::Index(_) | Link::Append => !types(owner).is_only(Types::ARRAY | Types::TEXT),
                Link::Field(name) => !self.declares(&owner, &facts.value(name).content),
            }
        };
        let is_absent = |count: usize| types(content_before(count, place, facts)).has(Types::ABSENT);

        (0..=place.links.len()).any(is_absent) || place.links.iter().enumerate().any(is_wrong)
    }

    fn warns_at_a_write(&self, place: &Place<Nothing>, facts: &Facts<'_>) -> bool {
        let is_wrong = |(position, link): (usize, &Link)| {
            let owner = content_before(position, place, facts);
            match link {
                Link::Index(_) | Link::Append => types(owner).has(Types::FALSE | Types::TEXT),
                Link::Field(name) => !self.declares(&owner, &facts.value(name).content),
            }
        };

        has_wrong_key(place, facts) || place.links.iter().enumerate().any(is_wrong)
    }

    fn declares(&self, owner: &Content, name: &Content) -> bool {
        let Some(name) = super::text(name) else { return false };
        let has_property = |class: &str| self.index.class(class).is_ok_and(|class| class.is_named("stdClass") || class.instance_property(&name).is_some());
        let is_declared = |atom: &Atom| matches!(atom, Atom::Object(_, class) if has_property(class));

        owner.kinds().is_empty() && owner.classes().iter().all(|class| has_property(class)) && owner.atoms().iter().all(is_declared)
    }
}

pub(super) fn has_deprecation(attributes: &[Attribute]) -> bool {
    attributes.iter().any(|attribute| attribute.name.eq_ignore_ascii_case(DEPRECATED))
}

fn content_before(count: usize, place: &Place<Nothing>, facts: &Facts<'_>) -> Content {
    facts.place(&Place { links: place.links[..count].to_vec(), ..place.clone() }).content
}

fn types(content: Content) -> Types {
    Types::of(&content)
}

fn is_loud(row: &Row) -> bool {
    !matches!(Mode::of(row), Some(Mode::Quiet | Mode::IsSet | Mode::IsEmpty | Mode::Exists | Mode::Raw))
}

fn has_wrong_key(place: &Place<Nothing>, facts: &Facts<'_>) -> bool {
    let is_wrong = |key: &Operand| types(facts.value(key).content).has(Types::FLOAT | Types::NOTHING);

    place.links.iter().any(|link| matches!(link, Link::Index(key) if is_wrong(key)))
}

fn can_be_converted(argument: &Argument, facts: &Facts<'_>) -> bool {
    let content = facts.value(argument.operand()).content;

    types(content.clone()).has(Types::FLOAT | Types::TEXT)
        || content.array().is_some_and(|shape| matches!(argument, Argument::Spread(_)) && shape.items().any(|(key, _)| *key != Key::Content))
}

fn can_warn(operator: Operator, types: Types) -> bool {
    let compares_number_as_bool = types.has(Types::FLOAT) && types.has(Types::BOOL | Types::NULL);
    let is_comparison = matches!(operator, Operator::Equal | Operator::NotEqual | Operator::Less | Operator::LessOrEqual | Operator::Compare);

    types.has(loud_types(operator)) || is_comparison && compares_number_as_bool
}

fn loud_types(operator: Operator) -> Types {
    let all = Types::MIXED | Types::ABSENT;
    match operator {
        Operator::Not | Operator::LogicalXor | Operator::ToBool | Operator::ToInt => Types::FLOAT | Types::ANY_OBJECT,
        Operator::Equal | Operator::NotEqual | Operator::Less | Operator::LessOrEqual | Operator::Compare => Types::ANY_OBJECT,
        Operator::Identical
        | Operator::NotIdentical
        | Operator::Copy
        | Operator::IsNull
        | Operator::Array
        | Operator::Count
        | Operator::ItemAt
        | Operator::KeyAt
        | Operator::WithLast
        | Operator::ToArray
        | Operator::ToObject
        | Operator::ToNull
        | Operator::Clone
        | Operator::Silence
        | Operator::Restore
        | Operator::Throwable
        | Operator::Unmatched
        | Operator::NoObject
        | Operator::Claimed
        | Operator::Destroy
        | Operator::Chain => Types::NONE,
        Operator::InstanceOf => Types::ABSENT,
        Operator::Items => all.without(Types::ARRAY | Types::ANY_OBJECT),
        Operator::Add | Operator::Subtract | Operator::Multiply | Operator::Divide | Operator::Power | Operator::Plus | Operator::Negate => {
            Types::TEXT | Types::ARRAY | Types::ANY_OBJECT
        }
        Operator::Concat | Operator::Echo | Operator::ToText => Types::FLOAT | Types::ARRAY | Types::ANY_OBJECT,
        Operator::ToFloat => Types::ANY_OBJECT,
        Operator::Modulo
        | Operator::And
        | Operator::Or
        | Operator::Xor
        | Operator::ShiftLeft
        | Operator::ShiftRight
        | Operator::Complement
        | Operator::Increment
        | Operator::Decrement => all.without(Types::INT),
        Operator::Map | Operator::WithElement | Operator::Spread | Operator::Typed | Operator::Converted | Operator::Offset => all,
    }
}
