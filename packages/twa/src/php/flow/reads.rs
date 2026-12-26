use super::Reader;
use super::functions::without_a_dollar;
use super::names::{OBJECT, field};
use crate::flow::{Captured, Name, Reads};
use mago_span::HasSpan;
use mago_syntax::cst::{ArrowFunction, Closure, Expression, Node};
use std::collections::BTreeSet;

type Names = BTreeSet<Name>;

impl<'arena> Reader<'_, '_, 'arena> {
    pub(super) fn reads<const N: usize>(
        &self,
        expressions: [&'arena Expression<'arena>; N],
    ) -> Reads {
        let mut names = Names::new();
        let mut calls = BTreeSet::new();
        for expression in expressions {
            self.names_in(Node::Expression(expression), &mut names);
            calls.extend(self.sites.within(expression.span()));
        }
        Reads {
            names: names.into_iter().collect(),
            calls: calls.into_iter().collect(),
        }
    }

    pub(super) fn captured_by_arrow(
        &self,
        closure: &'arena ArrowFunction<'arena>,
    ) -> Vec<Captured> {
        let names = self.names_in_arrow(closure).into_iter();
        let names = names.filter_map(|name| match name {
            Name::Local(name) => Some(Captured {
                name,
                is_shared: false,
            }),
            _ => None,
        });
        names.collect()
    }

    fn names_in(&self, node: Node<'arena, 'arena>, names: &mut Names) {
        let name = match node {
            Node::DirectVariable(variable) if variable.name != OBJECT => {
                Some(Name::Local(without_a_dollar(variable.name)))
            }
            Node::PropertyAccess(access) => field(access.object, &access.property),
            Node::NullSafePropertyAccess(access) => field(access.object, &access.property),
            Node::StaticPropertyAccess(access) => self.static_name(access),
            Node::ArrowFunction(closure) => return names.extend(self.names_in_arrow(closure)),
            Node::Closure(closure) => return names.extend(self.names_in_closure(closure)),
            _ => None,
        };
        match name {
            Some(name) => {
                names.insert(name);
            }
            None => node.visit_children(|child| self.names_in(child, names)),
        }
    }

    fn names_in_arrow(&self, closure: &'arena ArrowFunction<'arena>) -> Names {
        let mut names = Names::new();
        self.names_in(Node::Expression(closure.expression), &mut names);
        for parameter in closure.parameter_list.parameters.iter() {
            names.remove(&Name::Local(without_a_dollar(parameter.variable.name)));
        }
        names
    }

    fn names_in_closure(&self, closure: &'arena Closure<'arena>) -> Names {
        let mut names = Names::new();
        self.names_in(Node::Block(&closure.body), &mut names);
        names.retain(|name| !matches!(name, Name::Local(_)));
        if let Some(clause) = &closure.use_clause {
            self.names_in(Node::ClosureUseClause(clause), &mut names);
        }
        names
    }
}
