use super::cases::Cases;
use super::here::Here;
use super::{Bind, Made, Steps};
use crate::declaration::Visibility;
use crate::index::class::{Class, Method};
use crate::index::missing::Missing;
use crate::index::source::Origin;
use crate::language::{self, Function, Operator};
use crate::late::{Callee, ClassReference};
use std::rc::Rc;
use twa_ir::graph::{Creation, FunctionId, Instruction, Name, Operand, Reach};
use twa_ir::value::{Atom, Classes, Content, Kinds};

const CALL: &str = "__call";
const CALL_STATIC: &str = "__callstatic";
const COROUTINE: &str = "Generator";
pub(super) const CONSTRUCTOR: &str = "__construct";
const NAME: &str = "a method with a name that is not known";

pub(super) enum Target {
    Value(Operand),
    Methods { owner: Operand, targets: Vec<(Name, FunctionId)> },
    Native { function: Function, receiver: Option<Operand> },
    Library { class: Rc<Class>, name: Name, method: Option<Rc<Method>>, receiver: Option<Operand> },
    LibraryFunction(Name),
    Object { class: Rc<Class>, constructor: Option<FunctionId> },
    ObjectOfAbsent { class: Name, constructor: Function },
    NoObject { receiver: Operand, name: Name },
    Unknown(String),
}

struct Asked<'a> {
    class: &'a Name,
    called: &'a Name,
    name: &'a Name,
    is_from_object: bool,
}

enum Found {
    Routine(FunctionId),
    Static(FunctionId),
    Native(Function),
    Library(Rc<Class>, Option<Rc<Method>>),
}

impl Bind<'_> {
    pub(super) fn target(&self, callee: &Callee, steps: &mut Steps<'_>) -> Target {
        let here = self.here(steps);
        match callee {
            Callee::Function(names) => self.function_target(names, steps),
            Callee::Value(value) => self.value_target(value, steps),
            Callee::Method { receiver, name } => match steps.text(name) {
                Some(name) if name.eq_ignore_ascii_case(CONSTRUCTOR) && here.signature.is_some() => {
                    Target::Unknown("a constructor of an object that is there already".into())
                }
                Some(name) => self.method_target(receiver, &name, &here, steps),
                None => Target::Unknown(NAME.into()),
            },
            Callee::ClassMethod { class: ClassReference::Named(class), name } => match steps.text(name) {
                Some(name) => self.class_method(&Asked { class, called: class, name: &name, is_from_object: false }, None, &here, steps),
                None => Target::Unknown(NAME.into()),
            },
            Callee::Above { class, name, object, is_forward } => match steps.text(name) {
                Some(name) => {
                    let called = here.called.as_ref().filter(|_| *is_forward).unwrap_or(class);

                    self.class_method(&Asked { class, called, name: &name, is_from_object: false }, object.as_ref(), &here, steps)
                }
                None => Target::Unknown(NAME.into()),
            },
            Callee::ClassMethod { class, name } => match (&self.referred(class, steps)[..], steps.text(name)) {
                (_, None) => Target::Unknown(NAME.into()),
                ([class], Some(name)) => self.class_method(&Asked { class, called: class, name: &name, is_from_object: false }, None, &here, steps),
                _ => Target::Unknown("a class that is not known".into()),
            },
            Callee::New(ClassReference::Named(class)) => self.object(class, &here),
            Callee::New(ClassReference::Value(class)) => match steps.text(class) {
                Some(class) => self.object(&class, &here),
                None => Target::Unknown("an object of a class that is not known".into()),
            },
            Callee::New(ClassReference::Relative(_)) => Target::Unknown("a class that is not known".into()),
            Callee::ParentHook { .. } => Target::Unknown("a hook of the parent class".into()),
        }
    }

    pub(super) fn callee(&self, callee: &Callee, steps: &mut Steps<'_>) -> Operand {
        match self.target(callee, steps) {
            Target::Value(value) => value,
            Target::Methods { owner, targets } => steps.emit(Instruction::New(Creation::Method { owner, targets })),
            Target::Native { function, receiver: None } => Operand::Function(self.add(Made::Native(function))),
            Target::Library { class, name, receiver: None, .. } => Operand::Function(self.add(Made::Library { class: class.name().clone(), method: name })),
            Target::Native { .. } | Target::Library { .. } | Target::LibraryFunction(_) | Target::Object { .. } | Target::ObjectOfAbsent { .. } => {
                steps.unknown("Callable", "a callable value from a function of PHP or of a library", Reach::Values(self.values_here(steps)))
            }
            Target::NoObject { receiver, name } => no_object(receiver, &name, steps),
            Target::Unknown(reason) => steps.unknown("Call", reason, Reach::Values(self.values_here(steps))),
        }
    }

    fn function_target(&self, names: &[Name], steps: &Steps<'_>) -> Target {
        for (position, name) in names.iter().enumerate() {
            if self.library.has_function(name) {
                return Target::LibraryFunction(name.clone());
            }
            if let Some(function) = language::function(name).filter(|function| !self.is_replaced(*function)) {
                return Target::Native { function, receiver: None };
            }
            if let Ok(function) = self.index.function(name) {
                let is_other = |other: &Name| language::function(other).is_some() || self.index.function(other).is_ok();
                if names[position + 1..].iter().any(is_other) && !self.is_loaded(name, function, steps) {
                    return Target::Unknown(format!("the function {name} of a file that the code can load later"));
                }

                return Target::Value(Operand::Function(function));
            }
        }

        Target::Unknown(format!("the function {}", names[0]))
    }

    fn is_loaded(&self, name: &str, function: FunctionId, steps: &Steps<'_>) -> bool {
        let is_beside = || self.index.unit_with(function).is_some_and(|unit| unit.routines.contains(&self.source(steps.facts.function()).0));

        self.index.is_loaded(name) || is_beside()
    }

    fn object(&self, class: &str, here: &Here) -> Target {
        let class = match self.index.class(class) {
            Ok(class) => class,
            Err(missing) => {
                return match known_of_absent(&missing, CONSTRUCTOR) {
                    Some(constructor) => Target::ObjectOfAbsent { class: class.into(), constructor },
                    None => Target::Unknown(format!("the class {missing}")),
                };
            }
        };
        if self.is_of_library(&class, CONSTRUCTOR) {
            return Target::Object { class, constructor: None };
        }
        match self.method_of(&class, CONSTRUCTOR, here) {
            Err(reason) => Target::Unknown(reason),
            Ok(method) => {
                let own = method.filter(|method| language::method(&method.declared_in, CONSTRUCTOR).is_none());
                let constructor = own.map(|method| self.scoped(&method, class.name()));

                Target::Object { class, constructor }
            }
        }
    }

    fn class_method(&self, asked: &Asked<'_>, object: Option<&Operand>, here: &Here, steps: &Steps<'_>) -> Target {
        let Asked { class, name, .. } = asked;
        match self.found(asked, here) {
            Err(reason) => Target::Unknown(reason),
            Ok(Found::Static(function)) => Target::Value(Operand::Function(function)),
            Ok(Found::Routine(_)) => {
                let own = object.map(|object| classes(&steps.content(object))).unwrap_or_default();
                let mut targets = vec![];
                for own in own.iter().filter(|own| self.is_a(own, class)) {
                    if let Ok(Found::Routine(function)) = self.found(&Asked { called: own, ..*asked }, here) {
                        targets.push((own.clone(), function));
                    }
                }
                match object {
                    Some(object) if !targets.is_empty() => Target::Methods { owner: object.clone(), targets },
                    _ => Target::Unknown(format!("the method {class}::{name} without an object")),
                }
            }
            Ok(Found::Native(function)) => Target::Native { function, receiver: object.filter(|_| function.has_receiver()).cloned() },
            Ok(Found::Library(class, method)) => Target::Library { class, name: (*name).clone(), method, receiver: None },
        }
    }

    fn is_same_target(&self, first: &Target, second: &Target) -> bool {
        match (first, second) {
            (Target::Native { function: first, .. }, Target::Native { function: second, .. }) => first.name() == second.name(),
            (Target::Library { class: first, name, .. }, Target::Library { class: second, .. }) => {
                let owners = [first, second].map(|class| self.library.owner(class, name).map(Class::name));

                owners[0].is_some() && owners[0] == owners[1]
            }
            _ => false,
        }
    }

    fn method_target(&self, receiver: &Operand, name: &Name, here: &Here, steps: &Steps<'_>) -> Target {
        let content = steps.content(receiver);
        if !content.is_open() && !content.has_objects() && !content.is_known_callable() {
            return Target::NoObject { receiver: receiver.clone(), name: name.clone() };
        }
        if content.is_known_callable() && name.eq_ignore_ascii_case("__invoke") {
            return Target::Value(receiver.clone());
        }
        let mut targets = vec![];
        let mut others = vec![];
        for class in self.possible_classes(&content) {
            match self.found(&Asked { class: &class, called: &class, name, is_from_object: true }, here) {
                Ok(Found::Routine(function)) => targets.push((class, function)),
                Ok(Found::Static(function)) => others.push(Target::Value(Operand::Function(function))),
                Ok(Found::Native(function)) => others.push(Target::Native { function, receiver: Some(receiver.clone()) }),
                Ok(Found::Library(class, method)) => {
                    others.push(Target::Library { class, name: name.clone(), method, receiver: Some(receiver.clone()) });
                }
                Err(reason) => return Target::Unknown(reason),
            }
        }
        match (targets.is_empty(), others.pop()) {
            (true, Some(only)) if others.iter().all(|other| self.is_same_target(&only, other)) => only,
            (false, None) if !content.kinds().has(Kinds::OBJECT) => Target::Methods { owner: receiver.clone(), targets },
            _ => Target::Unknown(format!("the method {name} of an object that is not known")),
        }
    }

    pub(super) fn possible_classes(&self, content: &Content) -> Vec<Name> {
        let mut all = classes(content);
        for open in content.classes() {
            let Ok(class) = self.index.class(open) else { continue };
            let is_own = self.index.unit_of(&class).is_some_and(|unit| unit.origin == Origin::Project);
            if !is_own || class.declaration.flags.is_final {
                continue;
            }
            if class.declaration.flags.is_abstract {
                all.retain(|known| known != open);
            }
            all.extend(self.index.below(open).iter().cloned());
        }
        all.sort_unstable();
        all.dedup();

        all
    }

    pub(super) fn is_of_library(&self, class: &Class, name: &str) -> bool {
        let Some(owner) = self.library.owner(class, name) else { return false };
        let is_of_project = |class: &Class| self.index.unit_of(class).is_some_and(|unit| unit.origin == Origin::Project);
        let has_own_body = |method: Rc<Method>| !method.flags.is_abstract && self.index.class(&method.scope.class).is_ok_and(|class| is_of_project(&class));

        is_of_project(owner) || !class.method(name).ok().flatten().is_some_and(has_own_body)
    }

    fn found(&self, asked: &Asked<'_>, here: &Here) -> Result<Found, String> {
        let Asked { class, called, name, is_from_object } = asked;
        let class = match self.index.class(class) {
            Ok(class) => class,
            Err(missing) => return known_of_absent(&missing, name).map(Found::Native).ok_or_else(|| format!("the class {missing}")),
        };
        if self.is_of_library(&class, name) {
            let method = class.method(name).map_err(|missing| format!("the class {missing}"))?;

            return Ok(Found::Library(class, method));
        }
        let method = if *is_from_object { self.own_method(&class, name, here) } else { None };
        let method = method.map_or_else(|| self.method_of(&class, name, here), |method| Ok(Some(method)))?;
        if let Some(kind) = Cases::of(&class, name) {
            return Ok(Found::Static(self.add(Made::Cases { class: class.name().clone(), kind })));
        }
        let Some(method) = method else {
            let magic = if *is_from_object { CALL } else { CALL_STATIC };
            let native = language::method(class.name(), name).filter(|_| !matches!(class.method(magic), Ok(None)));

            return native.map(Found::Native).ok_or_else(|| format!("the method {}::{name}", class.name()));
        };
        if let Some(function) = language::method(&method.declared_in, name) {
            return Ok(Found::Native(function));
        }
        if method.flags.is_abstract {
            return Err(format!("the method {}::{name} without a body", class.name()));
        }
        let function = self.scoped(&method, called);

        Ok(if method.flags.is_static { Found::Static(function) } else { Found::Routine(function) })
    }

    pub(super) fn method_of(&self, class: &Class, name: &str, here: &Here) -> Result<Option<Rc<Method>>, String> {
        match class.method(name).map_err(|missing| format!("the class {missing}"))? {
            Some(method) if !self.is_visible(method.flags.visibility, &method.scope, here) => {
                Err(format!("the method {}::{name} that is not visible here", class.name()))
            }
            found => Ok(found),
        }
    }

    fn own_method(&self, class: &Class, name: &str, here: &Here) -> Option<Rc<Method>> {
        let scope = &here.scope.as_ref()?.class;
        let own = self.index.class(scope).ok()?.method(name).ok()??;
        let is_own = own.flags.visibility == Visibility::Private && own.scope.class == *scope;

        (is_own && self.is_a(class.name(), scope)).then_some(own)
    }

    pub(super) fn scoped(&self, method: &Method, called: &Name) -> FunctionId {
        self.add(Made::Scoped { function: method.function, scope: method.scope.clone(), called: called.clone(), given: None })
    }
}

pub(super) fn functions(content: &Content) -> Vec<FunctionId> {
    let function = |atom: &Atom| match atom {
        Atom::Function(function) | Atom::Closure(_, function) | Atom::Method(_, function) => Some(*function),
        Atom::Constant(_) | Atom::Object(..) | Atom::Cell(_) | Atom::Coroutine(_) => None,
    };

    content.atoms().iter().filter_map(function).collect()
}

pub(super) fn no_object(receiver: Operand, name: &str, steps: &mut Steps<'_>) -> Operand {
    steps.operator(Operator::NoObject, vec![receiver, Operand::text(name)])
}

pub(super) fn classes(content: &Content) -> Vec<Name> {
    let own = content.atoms().iter().filter_map(|atom| match atom {
        Atom::Object(_, class) => Some(class.clone()),
        Atom::Coroutine(_) => Some(COROUTINE.into()),
        Atom::Constant(_) | Atom::Function(_) | Atom::Closure(..) | Atom::Method(..) | Atom::Cell(_) => None,
    });
    let mut all: Vec<Name> = own.chain(content.classes().iter().cloned()).collect();
    all.sort_unstable();
    all.dedup();

    all
}

fn known_of_absent(missing: &Missing, name: &str) -> Option<Function> {
    let Missing::Absent(class) = missing else { return None };

    language::method(class, name)
}
