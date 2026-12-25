use super::super::{Engine, Outcome};
use super::methods::has_mark;
use crate::host::Stop;
use crate::value::Name;
use twa_php::declaration::{Parameter, Signature, Type};
use twa_php::index::class::{Class, Method};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Status {
    Same,
    Tentative,
    Different,
    Unclear,
}

impl Engine<'_> {
    pub(super) fn check_signature(&mut self, class: &Class, own: &Method, parent: &Method) -> Outcome<()> {
        self.absent.take();
        let mut status = self.compare_signatures(class, own, parent);
        if status == Status::Unclear {
            self.load_absent()?;
            status = self.compare_signatures(class, own, parent);
        }
        if status == Status::Same || status == Status::Tentative && has_mark(&own.signature, "ReturnTypeWillChange") {
            return Ok(());
        }

        Err(self.unknown("Method", format!("a changed signature of the method {}", own.name)))
    }

    fn load_absent(&mut self) -> Outcome<()> {
        if self.is_early {
            self.is_postponed = true;

            return Err(Stop::Fatal);
        }
        for name in self.absent.take() {
            match self.find_class(&name, true) {
                Err(Stop::Thrown(_)) => return Err(self.unknown("Class", "an exception during a declaration")),
                found => drop(found?),
            }
        }

        Ok(())
    }

    fn compare_signatures(&self, class: &Class, own: &Method, parent: &Method) -> Status {
        let (new, old) = (&own.signature, &parent.signature);
        if required(old) < required(new) || old.returns_reference && !new.returns_reference {
            return Status::Different;
        }
        let rest = |signature: &Signature| signature.parameters.last().filter(|last| last.variadic).cloned();
        let (new_rest, old_rest) = (rest(new), rest(old));
        if old_rest.is_some() && new_rest.is_none() {
            return Status::Different;
        }
        let mut status = Status::Same;
        for position in 0..new.parameters.len().max(old.parameters.len()) {
            let Some(before) = old.parameters.get(position).or(old_rest.as_ref()) else { continue };
            let Some(after) = new.parameters.get(position).or(new_rest.as_ref()) else { return Status::Different };
            let hint = |method: &Method, parameter: &Parameter| parameter.hint.as_ref().map_or(Type::Mixed, |hint| method.scope.hint(hint));
            match self.is_narrower(&hint(parent, before), &hint(own, after), class) {
                Some(true) => {}
                Some(false) => return Status::Different,
                None => status = Status::Unclear,
            }
            if after.by_reference != before.by_reference {
                return Status::Different;
            }
        }
        let Some(before) = &old.result else { return status };
        let is_tentative = old.path.is_empty() && !parent.name.eq_ignore_ascii_case("__tostring");
        let Some(after) = &new.result else {
            return match (is_tentative, status) {
                (false, _) => Status::Different,
                (true, Status::Same) => Status::Tentative,
                (true, status) => status,
            };
        };
        match self.is_narrower(&own.scope.hint(after), &parent.scope.hint(before), class) {
            Some(true) => status,
            Some(false) if is_tentative => Status::Tentative,
            Some(false) => Status::Different,
            None => Status::Unclear,
        }
    }

    pub(super) fn is_narrower(&self, narrow: &Type, wide: &Type, class: &Class) -> Option<bool> {
        let (narrow, wide) = (flat(narrow), flat(wide));
        if wide == [Type::Mixed] {
            return Some(narrow != [Type::Void]);
        }
        if narrow == [Type::Never] {
            return Some(true);
        }
        let is_added = |member: &&Type| !is_class(member) && !wide.contains(member);
        if narrow.iter().filter(is_added).any(|member| *member != Type::Late || !self.permits_self(&wide, class)) {
            return Some(false);
        }
        let mut result = Some(true);
        for member in narrow.iter().filter(|member| is_class(member)) {
            result = both(result, self.is_member_narrower(member, &wide, class));
            if result == Some(false) {
                return result;
            }
        }
        if result.is_none() {
            let names = narrow.iter().chain(&wide).flat_map(parts).filter_map(|part| if let Type::Class(name) = part { Some(name.clone()) } else { None });
            self.absent.borrow_mut().extend(names.filter(|name| !self.is_visible(&self.loaded_name(name), class)));
        }

        result
    }

    fn permits_self(&self, wide: &[Type], class: &Class) -> bool {
        let is_open = |member: &Type| self.type_class(member, class).is_some_and(|name| class.has_ancestor(&name));

        wide.contains(&Type::Object) || wide.iter().any(is_open)
    }

    fn is_member_narrower(&self, narrow: &Type, wide: &[Type], class: &Class) -> Option<bool> {
        let parts = parts(narrow);
        let is_loaded = |part: &Type| self.type_class(part, class).is_some_and(|name| self.is_visible(&name, class));
        let mut result = Some(false);
        if wide.contains(&Type::Object) {
            if parts.iter().any(is_loaded) {
                return Some(true);
            }
            result = None;
        }
        for member in wide.iter().filter(|member| is_class(member)) {
            let covers = |need: &Type| parts.iter().map(|part| self.is_kind(part, need, class)).fold(Some(false), either);
            let found = self::parts(member).iter().map(covers).fold(Some(true), both);
            result = either(result, found);
        }

        result
    }

    fn is_visible(&self, name: &str, class: &Class) -> bool {
        class.is_named(name) || self.classes.contains_key(name)
    }

    fn is_kind(&self, narrow: &Type, wide: &Type, class: &Class) -> Option<bool> {
        let (narrow, wide) = (self.type_class(narrow, class)?, self.type_class(wide, class)?);
        if narrow == wide {
            return Some(true);
        }
        if !self.is_visible(&narrow, class) || !self.is_visible(&wide, class) {
            return None;
        }
        if class.is_named(&narrow) {
            return Some(class.has_ancestor(&wide));
        }

        self.classes.get(&narrow).map(|narrow| narrow.is_named(&wide))
    }

    fn type_class(&self, hint: &Type, class: &Class) -> Option<Name> {
        match hint {
            Type::Class(name) => Some(self.loaded_name(name)),
            Type::Late => Some(self.loaded_name(class.name())),
            _ => None,
        }
    }

    fn loaded_name(&self, name: &Name) -> Name {
        let known = self.classes.get(&*name.to_ascii_lowercase());

        known.map_or(name, |known| &known.name).to_ascii_lowercase().into()
    }
}

fn required(signature: &Signature) -> usize {
    let is_needed = |parameter: &Parameter| !parameter.is_optional && !parameter.variadic;

    signature.parameters.iter().rposition(is_needed).map_or(0, |last| last + 1)
}

fn both(left: Option<bool>, right: Option<bool>) -> Option<bool> {
    match (left, right) {
        (Some(false), _) | (_, Some(false)) => Some(false),
        (Some(true), Some(true)) => Some(true),
        _ => None,
    }
}

fn either(left: Option<bool>, right: Option<bool>) -> Option<bool> {
    match (left, right) {
        (Some(true), _) | (_, Some(true)) => Some(true),
        (Some(false), Some(false)) => Some(false),
        _ => None,
    }
}

fn flat(hint: &Type) -> Vec<Type> {
    match hint {
        Type::Nullable(inner) => [vec![Type::Null], flat(inner)].concat(),
        Type::Union(members) => members.iter().flat_map(flat).collect(),
        Type::Bool => vec![Type::True, Type::False],
        Type::Iterable => vec![Type::Class("Traversable".into()), Type::Array],
        hint => vec![hint.clone()],
    }
}

fn is_class(hint: &Type) -> bool {
    matches!(hint, Type::Class(_) | Type::Intersection(_))
}

fn parts(member: &Type) -> &[Type] {
    match member {
        Type::Intersection(parts) => parts,
        member => std::slice::from_ref(member),
    }
}
