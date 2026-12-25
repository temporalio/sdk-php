use super::body::Body;
use super::reason::{ANY_CLASS, NO_CLASS, NO_PARENT};
use super::types::atoms;
use crate::graph::Reason;
use mago_codex::metadata::class_like::ClassLikeMetadata;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::scalar::TScalar;
use mago_codex::ttype::atomic::scalar::class_like_string::TClassLikeString;
use mago_syntax::cst::Expression;

pub enum Owner<'c> {
    Exactly(&'c ClassLikeMetadata),
    AnyOf(&'c ClassLikeMetadata),
}

type Found<'c> = Result<Owner<'c>, Reason>;

impl<'c, 'arena> Body<'c, 'arena> {
    pub(super) fn owners(&self, expression: &'arena Expression<'arena>) -> Vec<Found<'c>> {
        match expression.unparenthesized() {
            Expression::Identifier(name) => vec![self.exact_owner(self.names.get(name))],
            Expression::Self_(_) => vec![self.class().ok_or(NO_CLASS).map(|class| {
                if class.kind.is_trait() {
                    Owner::AnyOf(class)
                } else {
                    Owner::Exactly(class)
                }
            })],
            Expression::Static(_) => vec![self.class().ok_or(NO_CLASS).map(Owner::AnyOf)],
            Expression::Parent(_) => self.parents(),
            expression => {
                let kinds = self.kind(expression).map(atoms).unwrap_or_default();
                let values = kinds.into_iter().filter(|atomic| !atomic.is_null());
                let owners: Vec<_> = values.map(|atomic| self.owner_of(atomic)).collect();
                if owners.is_empty() {
                    vec![Err(ANY_CLASS)]
                } else {
                    owners
                }
            }
        }
    }

    fn exact_owner(&self, name: &[u8]) -> Found<'c> {
        self.classes.find(name).ok_or(NO_CLASS).map(Owner::Exactly)
    }

    fn any_owner(&self, atomic: &TAtomic) -> Found<'c> {
        match atomic {
            TAtomic::Object(object) => {
                let name = object.get_name().ok_or(ANY_CLASS)?;
                self.classes
                    .find(name.as_bytes())
                    .ok_or(NO_CLASS)
                    .map(Owner::AnyOf)
            }
            TAtomic::GenericParameter(parameter) => match parameter.constraint.types.as_ref() {
                [atomic] => self.any_owner(atomic),
                _ => Err(ANY_CLASS),
            },
            _ => Err(ANY_CLASS),
        }
    }

    fn owner_of(&self, atomic: &TAtomic) -> Found<'c> {
        match atomic {
            TAtomic::Scalar(TScalar::ClassLikeString(text)) => match text {
                TClassLikeString::Literal { value } => self.exact_owner(value.as_bytes()),
                TClassLikeString::Any { .. } => Err(ANY_CLASS),
                TClassLikeString::Generic { constraint, .. }
                | TClassLikeString::OfType { constraint, .. } => self.any_owner(constraint),
            },
            TAtomic::Scalar(TScalar::String(text)) => text
                .get_known_literal_value()
                .ok_or(ANY_CLASS)
                .and_then(|name| self.exact_owner(name)),
            atomic => self.any_owner(atomic),
        }
    }

    fn parents(&self) -> Vec<Found<'c>> {
        let Some(class) = self.class() else {
            return vec![Err(NO_CLASS)];
        };
        let codebase = self.classes.codebase;
        let parents: Vec<_> = if class.kind.is_trait() {
            let names = codebase
                .all_class_like_descendants
                .get(&class.name)
                .into_iter()
                .flatten();
            let users = names
                .filter_map(|name| codebase.class_likes.get(name))
                .map(Box::as_ref);
            let users = users.filter(|user| user.used_traits.contains(&class.name));
            self.classes
                .each_seen(users, |user| user.direct_parent_class)
        } else {
            class.direct_parent_class.into_iter().collect()
        };
        let owners: Vec<_> = parents
            .into_iter()
            .map(|parent| self.exact_owner(parent.as_bytes()))
            .collect();
        if owners.is_empty() {
            vec![Err(NO_PARENT)]
        } else {
            owners
        }
    }
}
