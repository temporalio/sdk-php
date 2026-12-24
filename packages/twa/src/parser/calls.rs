use super::Lowering;
use super::source::text;
use crate::ast::{Argument, Expr, Item, Node, Operator};
use crate::types::WORKFLOW;
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn call(&self, call: &cst::Call) -> Node {
        match call {
            cst::Call::Function(call) => {
                let arguments = self.arguments(&mut call.argument_list.arguments.iter());
                match call.function {
                    cst::Expression::Identifier(identifier) => {
                        let name = text(self.names.get(identifier)).trim_start_matches('\\').to_string();
                        let short = text(identifier.last_segment());
                        let is_exact = self.names.is_imported(identifier) || identifier.value().contains(&b'\\');
                        let node = Node::Function { fallback: (!is_exact && name != short).then(|| short.into()), name, arguments };
                        crate::prelude::rewritten(node, &self.at(call))
                    }
                    callee => {
                        let callee = self.boxed(callee);
                        self.dynamic(&callee, |name| crate::prelude::applied(name, arguments.clone())).unwrap_or(Node::Invoke { callee, arguments })
                    }
                }
            }
            cst::Call::Method(call) => match &call.method {
                cst::ClassLikeMemberSelector::Identifier(name) => {
                    let owner = self.boxed(call.object);
                    let (name, arguments) = (text(name.value), self.arguments(&mut call.argument_list.arguments.iter()));
                    let is_this = matches!(&owner.node, Node::Variable(this) if this == "this");
                    let arguments = if is_this { self.with_references(&name, arguments) } else { arguments };
                    Node::Method { owner, arguments: crate::prelude::callbacks(&name, arguments), name }
                }
                method => {
                    let (owner, arguments) = (self.boxed(call.object), self.arguments(&mut call.argument_list.arguments.iter()));
                    self.selected(method, |name| Node::Method { owner: owner.clone(), arguments: crate::prelude::callbacks(&name, arguments.clone()), name })
                        .unwrap_or(Node::Unsupported("dynamic method"))
                }
            },
            cst::Call::NullSafeMethod(call) => match &call.method {
                cst::ClassLikeMemberSelector::Identifier(name) => {
                    let (first, owner) = self.kept(call.object);
                    let at = owner.at.clone();
                    let condition =
                        Expr { at: at.clone(), node: Node::Binary(Operator::Identical, Box::new(first), Box::new(Expr { at: at.clone(), node: Node::Null })) };
                    let method =
                        Node::Method { owner: Box::new(owner), name: text(name.value), arguments: self.arguments(&mut call.argument_list.arguments.iter()) };
                    Node::Ternary {
                        condition: Box::new(condition),
                        then: Box::new(Expr { at: at.clone(), node: Node::Null }),
                        otherwise: Box::new(Expr { at, node: method }),
                    }
                }
                _ => Node::Unsupported("dynamic method"),
            },
            cst::Call::StaticMethod(call) => match (self.known_class(call.class), &call.method) {
                (Some(class), cst::ClassLikeMemberSelector::Identifier(name)) => {
                    let (name, arguments) = (text(name.value), self.arguments(&mut call.argument_list.arguments.iter()));
                    let arguments = if matches!(class.as_str(), "self" | "static") { self.with_references(&name, arguments) } else { arguments };
                    let arguments = if class == WORKFLOW { crate::prelude::callbacks(&name, arguments) } else { arguments };
                    let closure = match &arguments[..] {
                        [argument] if class == "Closure" && name == "fromCallable" => crate::prelude::from_callable(&argument.value),
                        _ => None,
                    };
                    closure.unwrap_or(Node::StaticMethod { class, name, arguments })
                }
                (Some(class), method) => {
                    let arguments = self.arguments(&mut call.argument_list.arguments.iter());
                    let arguments = |name: &str| if class == WORKFLOW { crate::prelude::callbacks(name, arguments.clone()) } else { arguments.clone() };
                    self.selected(method, |name| Node::StaticMethod { class: class.clone(), arguments: arguments(&name), name })
                        .unwrap_or(Node::Unsupported("dynamic call"))
                }
                _ => Node::Unsupported("dynamic call"),
            },
        }
    }

    pub(super) fn arguments<'b>(&self, given: &mut dyn Iterator<Item = &'b cst::Argument<'b>>) -> Vec<Argument> {
        let (mut named, mut unpacked) = (false, false);
        let mut result = vec![];
        for argument in given {
            let misordered = match argument {
                cst::Argument::Positional(item) if named && item.ellipsis.is_some() => Some("Cannot use argument unpacking after named arguments"),
                cst::Argument::Positional(_) if named => Some("Cannot use positional argument after named argument"),
                cst::Argument::Positional(item) if unpacked && item.ellipsis.is_none() => Some("Cannot use positional argument after argument unpacking"),
                _ => None,
            };
            if let Some(message) = misordered {
                self.misordered.borrow_mut().get_or_insert_with(|| (self.at(argument), message));
            }
            match argument {
                cst::Argument::Positional(item) if item.ellipsis.is_some() => {
                    unpacked = true;
                    result.extend(self.unpacked(item));
                }
                cst::Argument::Positional(item) => result.push(Argument { name: None, value: self.expression(item.value) }),
                cst::Argument::Named(item) => {
                    named = true;
                    result.push(Argument { name: Some(text(item.name.value)), value: self.expression(item.value) });
                }
            }
        }

        result
    }

    pub(super) fn unpacked(&self, item: &cst::PositionalArgument) -> Vec<Argument> {
        let at = self.at(item);
        let value = self.expression(item.value);
        match value.node {
            Node::Array(items) if let Some(arguments) = spread(&items) => arguments,
            Node::Variable(name) if let Some(&count) = self.unpacked.borrow().get(&name) => (0..count)
                .map(|index| {
                    let array = Box::new(Expr { at: at.clone(), node: Node::Variable(name.clone()) });
                    let key = Some(Box::new(Expr { at: at.clone(), node: Node::Int(index as i64) }));
                    Argument { name: None, value: Expr { at: at.clone(), node: Node::Index { array, key } } }
                })
                .collect(),
            _ => vec![Argument { name: None, value: Expr { at, node: Node::Unpack(Box::new(value)) } }],
        }
    }
}

fn spread(items: &[Option<Item>]) -> Option<Vec<Argument>> {
    let mut arguments: Vec<Argument> = vec![];
    for item in items {
        let item = item.as_ref()?;
        let name = match &item.key {
            None => None,
            Some(Expr { node: Node::String(key), .. })
                if key.parse::<i64>().is_err() && !arguments.iter().any(|argument| argument.name.as_ref() == Some(key)) =>
            {
                Some(key.clone())
            }
            Some(_) => return None,
        };
        arguments.push(Argument { name, value: item.value.clone() });
    }

    Some(arguments)
}

pub(super) fn complete<'a>(argument: &cst::PartialArgument<'a>) -> Option<cst::Argument<'a>> {
    match argument {
        cst::PartialArgument::Positional(item) => Some(cst::Argument::Positional(item.clone())),
        cst::PartialArgument::Named(item) => Some(cst::Argument::Named(item.clone())),
        _ => None,
    }
}
