use super::Bind;
use super::here::Here;
use super::member::Member;
use super::target::CONSTRUCTOR;
use crate::declaration::{ClassKind, Type, Visibility};
use crate::index::class::{Class, Method, Property};
use crate::index::missing::Role;
use crate::index::source::Origin;
use crate::language::{Mode, Types};
use crate::late::{Instruction, Routine};
use std::rc::Rc;
use twa_ir::graph::{Constant, Link, Operand};
use twa_ir::value::{Atom, Content, Kinds};

const EMPTY: &str = "stdClass";
const CLOSED: [&str; 4] = ["Closure", "Generator", "WeakReference", "WeakMap"];
const READERS: [&str; 1] = ["__get"];
const TESTERS: [&str; 2] = ["__isset", "__get"];
const WRITERS: [&str; 1] = ["__set"];
const REMOVERS: [&str; 1] = ["__unset"];
const OPENERS: [&str; 2] = ["__get", "__set"];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Action {
    Read(Mode),
    Write,
    Enter,
    Open,
    Clear,
    Refer,
    Remove,
}

pub(super) struct Asked<'a> {
    pub name: &'a str,
    pub action: Action,
    pub is_first: bool,
    pub now: &'a Content,
    pub here: &'a Here,
}

impl Action {
    pub fn is_quiet(self) -> bool {
        matches!(self, Self::Read(Mode::Quiet | Mode::IsSet | Mode::IsEmpty | Mode::Exists | Mode::Raw))
    }

    pub fn at(self, next: Option<&Link>) -> Self {
        match (self, next) {
            (action, None) => action,
            (Self::Read(_), _) => Self::Read(Mode::Quiet),
            (Self::Remove, _) => Self::Clear,
            (_, Some(Link::Field(_))) => Self::Enter,
            (_, Some(Link::Index(_) | Link::Append)) => Self::Open,
        }
    }

    pub fn is_read(self) -> bool {
        matches!(self, Self::Read(_))
    }

    fn magic(self) -> &'static [&'static str] {
        match self {
            Self::Read(_) if self.is_quiet() => &TESTERS,
            Self::Read(_) => &READERS,
            Self::Write => &WRITERS,
            Self::Remove => &REMOVERS,
            Self::Enter | Self::Open | Self::Clear | Self::Refer => &OPENERS,
        }
    }
}

impl Bind<'_> {
    pub(super) fn properties(&self, owner: &Content, asked: &Asked<'_>) -> Result<Vec<Option<Rc<Property>>>, String> {
        let is_object = |atom: &Atom| matches!(atom, Atom::Object(..));
        if owner.kinds().has(Kinds::OBJECT | Kinds::FUNCTION) || owner.atoms().iter().any(|atom| !atom.is_constant() && !is_object(atom)) {
            return Err("a property of an object that is not known".into());
        }
        if asked.name.starts_with('\0') {
            return Err("a property with a name that PHP refuses".into());
        }
        let mut found = vec![];
        for name in self.possible_classes(owner) {
            let class = self.index.class(&name).map_err(|missing| format!("a property of the class {missing}"))?;
            let is_open = owner.classes().iter().any(|open| self.index.class(open).is_ok_and(|open| self.index.is_a(&class, open.name()) == Ok(true)));
            found.push(self.property(&class, is_open, asked)?);
        }

        Ok(found)
    }

    fn property(&self, class: &Class, is_open: bool, asked: &Asked<'_>) -> Result<Option<Rc<Property>>, String> {
        let name = asked.name;
        let magic = asked.action.magic().iter().find(|method| !matches!(class.method(method), Ok(None)));
        let property = match self.member(class, name, asked.here) {
            Member::Own(property) => property,
            Member::Hidden => return Err(format!("the property {}::{name} that is not visible here", class.name())),
            Member::Missing if !is_open && is_there(class, asked) => return Ok(None),
            Member::Missing => {
                return match magic {
                    Some(method) => Err(format!("the property {name} through {}::{method}", class.name())),
                    None => self.undeclared(class, is_open, asked).map(|()| None),
                };
            }
        };
        if !class.instance_property(name).is_some_and(|first| Rc::ptr_eq(first, &property)) {
            return Err(format!("the property {}::{name} with the name of a different property", class.name()));
        }
        let own = [property.get, property.set];
        let is_inside = asked.here.routine.is_some_and(|routine| own.contains(&Some(routine)));
        let has_hook = match asked.action {
            _ if is_inside => false,
            Action::Read(_) => property.is_virtual || property.get.is_some(),
            Action::Write => property.is_virtual || property.set.is_some(),
            Action::Enter | Action::Open | Action::Clear | Action::Refer | Action::Remove => property.is_virtual || own.iter().any(Option::is_some),
        };
        if has_hook {
            return Err(format!("the property {}::{name} with a hook", class.name()));
        }
        if let (Some(method), true) = (magic, asked.now.has(&Constant::Absent)) {
            return Err(format!("the property {name} that can be absent, through {}::{method}", class.name()));
        }
        self.check_write(&property, asked)?;

        Ok(Some(property))
    }

    fn undeclared(&self, class: &Class, is_open: bool, asked: &Asked<'_>) -> Result<(), String> {
        let name = asked.name;
        if class.is_named(EMPTY) {
            return Ok(());
        }
        let is_library = self.index.unit_of(class).is_none_or(|unit| unit.origin == Origin::Library);
        let is_final = class.declaration.flags.is_final || class.declaration.kind == ClassKind::Enum;
        if class.missing_ancestor(Role::Parent).is_some() || is_library || is_open && !is_final {
            return Err(format!("the property {}::{name} without a declaration", class.name()));
        }
        if class.instance_property(name).is_some() {
            return Err(format!("the property {}::{name} with the name of a private property of a parent class", class.name()));
        }
        let is_closed =
            class.declaration.flags.is_readonly || class.declaration.kind == ClassKind::Enum || CLOSED.iter().any(|closed| class.has_ancestor(closed));
        if is_closed && !asked.action.is_read() {
            return Err(format!("a new property of an object of {}", class.name()));
        }

        Ok(())
    }

    fn is_only_writer(&self, property: &Property, here: &Here) -> bool {
        let Ok(class) = self.index.class(&property.scope.class) else { return false };
        let Ok(Some(constructor)) = class.method(CONSTRUCTOR) else { return false };
        let is_other = |method: &&Rc<Method>| method.function != constructor.function;

        here.routine == Some(constructor.function)
            && constructor.scope.class == property.scope.class
            && !class.methods.values().filter(is_other).any(|method| writes(&self.index.routine(method.function).routine, property.name.as_bytes()))
    }

    pub(super) fn check_write(&self, property: &Property, asked: &Asked<'_>) -> Result<(), String> {
        let (name, now, owner) = (asked.name, asked.now, &property.scope.class);
        let is_empty = |content: &Content| content.single() == Some(&Atom::Constant(Constant::Absent)) || content.is_nothing();
        let types = Types::of(now);
        if asked.action.is_read() {
            return Ok(());
        }
        if matches!(asked.action, Action::Enter | Action::Open | Action::Clear) && types.is_only(Types::ANY_OBJECT) && !is_empty(now) {
            return Ok(());
        }
        let writes = property.flags.write_visibility.or(property.flags.is_readonly.then_some(Visibility::Protected));
        if writes.is_some_and(|visibility| !self.is_visible(visibility, &property.scope, asked.here)) {
            return Err(format!("a change of the property {owner}::{name} that is not permitted here"));
        }
        if property.flags.is_readonly && !(asked.action == Action::Write && (is_empty(now) || asked.is_first && self.is_only_writer(property, asked.here))) {
            return Err(format!("a change of the readonly property {owner}::{name}"));
        }
        let takes_array = property.hint.as_ref().is_none_or(admits_array);
        if asked.action == Action::Open && !takes_array && types.has(Types::NOTHING | Types::FALSE) {
            return Err(format!("an array in the property {owner}::{name} of a different type"));
        }

        Ok(())
    }
}

fn is_there(class: &Class, asked: &Asked<'_>) -> bool {
    let shows_an_absent_property = !matches!(class.method("__get"), Ok(None));

    shows_an_absent_property && class.instance_property(asked.name).is_none() && !asked.now.is_nothing() && !asked.now.has(&Constant::Absent)
}

fn writes(routine: &Routine, name: &[u8]) -> bool {
    let mut steps = routine.blocks.iter().flat_map(|block| &block.steps);

    steps.any(|step| match &step.instruction {
        Instruction::Store(place, _) => matches!(place.links.last(), Some(Link::Field(Operand::Constant(Constant::Text(own)))) if **own == *name),
        _ => false,
    })
}

fn admits_array(hint: &Type) -> bool {
    match hint {
        Type::Array | Type::Iterable | Type::Mixed => true,
        Type::Nullable(inner) => admits_array(inner),
        Type::Union(members) => members.iter().any(admits_array),
        _ => false,
    }
}
