use super::Way;
use twa_ir::graph::{Instruction, Link, Nothing, Place, Step};
use twa_ir::questions::{At, Node};
use twa_php::language::Identity;

pub fn way_of_an_identity(identity: Identity, node: &Node, at: At<'_>, step: &Step<Nothing>) -> Way<Identity> {
    let next = match &step.instruction {
        _ if node.is_test() => of_a_test(identity),
        Instruction::Load(place, _) => of_a_load(identity, node, at, place),
        Instruction::Compute(row, operands) => {
            let used = operands.iter().enumerate().filter(|(_, operand)| node.is_in(at.context, operand));

            used.map(|(position, _)| identity.after(row, position)).max().unwrap_or(identity)
        }
        _ => identity,
    };

    if next == identity { Way::On } else { Way::As(next, None) }
}

fn of_a_test(identity: Identity) -> Identity {
    match identity {
        Identity::Number | Identity::Content => Identity::Content,
        Identity::Key | Identity::Item => Identity::Item,
    }
}

fn of_a_load(identity: Identity, node: &Node, at: At<'_>, place: &Place<Nothing>) -> Identity {
    let is_item = |link: &Link| matches!(link, Link::Index(_));
    let is_the_key = |link: &Link| matches!(link, Link::Index(key) if node.is_in(at.context, key));
    match identity {
        Identity::Number if place.links.iter().any(is_the_key) => Identity::Item,
        Identity::Key if place.links.iter().any(is_item) => Identity::Item,
        _ => identity,
    }
}
