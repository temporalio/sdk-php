use super::body::Body;
use super::owner::Owner;
use super::types::atoms;
use mago_codex::ttype::TType;
use mago_codex::ttype::atomic::TAtomic;
use mago_codex::ttype::atomic::reference::TReference;
use mago_span::HasSpan;
use mago_syntax::cst::{Call, Expression};

const CONSTRUCTOR: &str = "__construct";

impl<'arena> Body<'_, 'arena> {
    pub(super) fn name_of_call(&self, call: &'arena Call<'arena>) -> String {
        match call {
            Call::Function(call) => match call.function.unparenthesized() {
                Expression::Identifier(_) => {
                    let name = self.text(call.function);
                    name.trim_start_matches('\\').to_string()
                }
                function => self.text(function),
            },
            Call::Method(call) => self.name_of_method(call.object, &call.method),
            Call::NullSafeMethod(call) => self.name_of_method(call.object, &call.method),
            Call::StaticMethod(call) => {
                member(&self.names_of_owners(call.class), self, &call.method)
            }
        }
    }

    pub(super) fn name_of_constructor(&self, class: &'arena Expression<'arena>) -> String {
        format!("{}::{CONSTRUCTOR}", self.names_of_owners(class))
    }

    fn name_of_method(&self, object: &'arena Expression<'arena>, method: &impl HasSpan) -> String {
        let Some(kind) = self.kind(object) else {
            return self.text(method);
        };
        let classes = self.names_of_classes(&atoms(kind));
        let owner = classes.unwrap_or_else(|| kind.get_id().to_string());
        member(&owner, self, method)
    }

    pub(super) fn names_of_classes(&self, atoms: &[&TAtomic]) -> Option<String> {
        let classes = atoms.iter().filter_map(|atomic| match atomic {
            TAtomic::Object(object) => object.get_name(),
            TAtomic::Reference(TReference::Symbol { name, .. }) => Some(*name),
            _ => None,
        });
        joined(classes.map(|class| self.original_name(class.as_bytes())))
    }

    fn names_of_owners(&self, class: &'arena Expression<'arena>) -> String {
        let owners = self.owners(class).into_iter().flatten();
        let names = owners.map(|owner| match owner {
            Owner::Exactly(class) | Owner::AnyOf(class) => class.original_name.to_string(),
        });
        joined(names).unwrap_or_else(|| match class.unparenthesized() {
            Expression::Identifier(name) => {
                String::from_utf8_lossy(self.names.get(name)).into_owned()
            }
            class => self.text(class),
        })
    }

    pub(super) fn original_name(&self, class: &[u8]) -> String {
        match self.classes.find(class) {
            Some(class) => class.original_name.to_string(),
            None => String::from_utf8_lossy(class).into_owned(),
        }
    }
}

fn member(owner: &str, body: &Body, method: &impl HasSpan) -> String {
    format!("{owner}::{}", body.text(method))
}

fn joined(names: impl Iterator<Item = String>) -> Option<String> {
    let mut names: Vec<_> = names.collect();
    names.sort();
    names.dedup();
    (!names.is_empty()).then(|| names.join("|"))
}
