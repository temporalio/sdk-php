use crate::declared::{Arguments, Interface, may_declare};
use std::rc::Rc;
use twa_php::declaration::{ClassKind, Signature, Type};
use twa_php::index::Index;
use twa_php::index::class::{Class, Method};
use twa_php::index::missing::Missing;

const INTERFACE: &str = "Temporal\\Workflow\\WorkflowInterface";
const START: &str = "Temporal\\Workflow\\WorkflowMethod";
const INITIAL: &str = "Temporal\\Workflow\\WorkflowInit";
const SIGNAL: &str = "Temporal\\Workflow\\SignalMethod";
const QUERY: &str = "Temporal\\Workflow\\QueryMethod";
const UPDATE: &str = "Temporal\\Workflow\\UpdateMethod";
const VALIDATOR: &str = "Temporal\\Workflow\\UpdateValidatorMethod";
const CONSTRUCTOR: &str = "__construct";

pub struct Workflow {
    pub class: Rc<Class>,
    pub start: Rc<Method>,
    pub input: Rc<Method>,
    pub constructor: Option<Rc<Method>>,
    pub has_initial: bool,
    pub signals: Vec<Message>,
    pub updates: Vec<Message>,
    pub queries: Vec<Message>,
}

pub struct Message {
    pub name: String,
    pub handler: Rc<Method>,
    pub validator: Option<Rc<Method>>,
}

impl Workflow {
    pub fn of(index: &Index, name: &str) -> Result<Option<Self>, Missing> {
        let class = match index.class(name) {
            Err(missing) if !may_declare(index, &missing, INTERFACE) => return Ok(None),
            class => class?,
        };
        if class.declaration.kind != ClassKind::Class || class.declaration.flags.is_abstract {
            return Ok(None);
        }
        let Some(interface) = Interface::of(index, name).filter(|interface| interface.declaring(INTERFACE).is_some()) else { return Ok(None) };
        let own = |attribute| methods(&class, &interface, attribute);
        let Some((start, _)) = own(START)?.into_iter().next() else { return Ok(None) };
        let named = |attribute, field| -> Result<Vec<_>, Missing> {
            let name = |(method, arguments): (Rc<Method>, Arguments)| (arguments.text(0, field).unwrap_or_else(|| method.name.to_string()), method);

            Ok(own(attribute)?.into_iter().map(name).collect())
        };
        let validators = named(VALIDATOR, "forUpdate")?;
        let validator = |name: &String| validators.iter().find(|(update, _)| update == name).map(|(_, method)| method.clone());
        let message = |(name, handler): (String, Rc<Method>)| Message { validator: validator(&name), name, handler };

        let constructor = class.method(CONSTRUCTOR)?;
        let has_initial = !own(INITIAL)?.is_empty();

        Ok(Some(Self {
            input: input(&start, constructor.as_ref().filter(|_| has_initial)),
            start,
            constructor,
            has_initial,
            signals: named(SIGNAL, "name")?.into_iter().map(message).collect(),
            updates: named(UPDATE, "name")?.into_iter().map(message).collect(),
            queries: named(QUERY, "name")?.into_iter().map(|(name, handler)| Message { name, handler, validator: None }).collect(),
            class,
        }))
    }

    pub fn is_without_start(index: &Index, name: &str) -> bool {
        let Ok(class) = index.class(name) else { return false };
        let Some(interface) = Interface::of(index, name) else { return false };
        let is_concrete = class.declaration.kind == ClassKind::Class && !class.declaration.flags.is_abstract;

        is_concrete && interface.declaring(INTERFACE).is_some() && interface.methods(START).is_empty()
    }

    pub fn messages(&self) -> [(&'static str, &[Message]); 2] {
        [("signal", &self.signals), ("update", &self.updates)]
    }
}

fn input(start: &Rc<Method>, constructor: Option<&Rc<Method>>) -> Rc<Method> {
    let declared = start.signature.parameters.len();
    let Some(constructor) = constructor.filter(|constructor| constructor.signature.parameters.len() > declared) else { return start.clone() };
    let mut parameters = constructor.signature.parameters.clone();
    let decoded = parameters[declared..].iter().take_while(|parameter| !parameter.hint.as_ref().is_some_and(names_a_class)).count();
    parameters.truncate(declared + decoded);

    Rc::new(Method {
        name: constructor.name.clone(),
        function: constructor.function,
        signature: Rc::new(Signature { parameters, ..(*constructor.signature).clone() }),
        flags: constructor.flags,
        scope: constructor.scope.clone(),
        declared_in: constructor.declared_in.clone(),
    })
}

pub(crate) fn names_a_class(hint: &Type) -> bool {
    match hint {
        Type::Class(_) | Type::Late | Type::Scope | Type::Parent | Type::Intersection(_) => true,
        Type::Nullable(inner) => names_a_class(inner),
        Type::Union(each) => each.iter().all(names_a_class),
        _ => false,
    }
}

fn methods(class: &Class, interface: &Interface<'_>, attribute: &str) -> Result<Vec<(Rc<Method>, Arguments)>, Missing> {
    let mut found: Vec<(Rc<Method>, Arguments)> = vec![];
    for (declared, arguments) in interface.methods(attribute) {
        let Some(method) = class.method(&declared.name)? else { continue };
        if found.iter().all(|(known, _)| known.name != method.name) {
            found.push((method, arguments));
        }
    }

    Ok(found)
}
