use crate::client;
use crate::entry;
use crate::sdk::{self, MessageKind, Method, resolve};
use std::rc::Rc;
use twa_ir::effect::Effect;
use twa_ir::graph::{Argument, Constant, Instruction, Key, Name, Nothing, Operand, Reach, Row};
use twa_ir::value::{Atom, Content};
use twa_php::bind::{self, Request, Steps};
use twa_php::index::class::{self, Class};
use twa_php::index::package::Package;
use twa_php::language::Operator;

const CONSTRUCTOR: &str = "__construct";
const CONTEXTS: [&str; 2] = ["Temporal\\Workflow\\WorkflowContextInterface", "Temporal\\Workflow\\ScopedContextInterface"];
const LIBRARIES: [&str; 2] = ["Temporal\\", "React\\"];
const LOGGERS: &str = "Psr\\Log\\";

const SDK: &str = "temporal/sdk";
const FACADE: &str = "Temporal\\Workflow::";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Library {
    AnyRun,
    Replay,
}

impl bind::Library for Library {
    fn owner<'c>(&self, class: &'c Class, method: &str) -> Option<&'c Class> {
        if sdk::is_proxy(class.name()) && method != CONSTRUCTOR {
            Some(class)
        } else {
            found(class, method).map(|(owner, _)| owner).or_else(|| client::owner(class))
        }
    }

    fn reads(&self, package: &Package) -> bool {
        *package.name == *SDK || package.requires.iter().any(|name| **name == *SDK)
    }

    fn has_function(&self, name: &str) -> bool {
        sdk::method(name).is_some()
    }

    fn call(&self, request: &Request<'_>, steps: &mut Steps<'_>) -> Operand {
        let arguments = request.arguments.iter().cloned();
        let method = match request.class {
            Some(class) => found(class, request.name).map(|(_, method)| method),
            None => sdk::method(request.name),
        };
        if let Some(method) = method {
            let receiver = request.receiver.iter().filter(|_| !method.name.starts_with(FACADE)).cloned();

            return resolve(method, None, &receiver.chain(arguments).collect::<Vec<_>>(), request.bind, steps);
        }
        if let Some(class) = request.class.filter(|class| client::owner(class).is_some()) {
            return client::call(request, class, steps);
        }
        let contracts = contracts(request, steps);
        if contracts.len() > 1 && request.named.is_empty() {
            let function = entry::choice(request.bind, &request.name.into(), &contracts, request.arguments.len());
            let given = request.receiver.iter().cloned().chain(arguments).map(Argument::Value).collect();

            return steps.emit(Instruction::Call(Operand::Function(function), given));
        }
        let Some(called) = contracts.first().filter(|_| contracts.len() == 1).and_then(|contract| called(request, contract)) else {
            return steps.unknown("Stub", format!("the method {} of a stub that is not known", request.name), reach(request));
        };
        let ordered = match &called.handler {
            Some(handler) => sdk::ordered(request.bind, handler, &request.arguments, &request.named, steps),
            None => Ok(arguments.chain(request.named.iter().map(|(_, value)| value.clone())).collect()),
        };
        let ordered = match ordered {
            Ok(ordered) => ordered,
            Err(message) => return sdk::wrong_arguments(&message, request.bind, steps),
        };
        let list = steps.operator(Operator::Array, ordered);
        let given: Vec<_> = request.receiver.iter().cloned().chain([list]).collect();

        resolve(called.method, Some(called.takes), &given, request.bind, steps)
    }

    fn effect(&self, row: &Row, operands: &[Content]) -> Option<Effect> {
        if *self == Self::Replay && &*row.name == sdk::IS_REPLAYING {
            return Some(Effect::pure(Content::constant(Constant::Bool(true))));
        }

        sdk::method(&row.name).map(|method| (method.effect)(operands))
    }

    fn is_apart(&self, row: &Row) -> bool {
        let is_message = |handler: &sdk::Handler| handler.kind == MessageKind::Query || handler.validator.is_some();

        &*row.name == sdk::SIDE_EFFECT || sdk::method(&row.name).and_then(|method| method.handler.as_ref()).is_some_and(is_message)
    }

    fn is_stub(&self, class: &str) -> bool {
        sdk::is_proxy(class)
    }
}

fn contracts(request: &Request<'_>, steps: &Steps<'_>) -> Vec<Name> {
    let Some(receiver) = &request.receiver else { return vec![] };
    let content = steps.facts.field(receiver, &Key::Text(sdk::CONTRACT.as_bytes().into())).content.without(&Constant::Absent);
    let name = |atom: &Atom| match atom {
        Atom::Constant(Constant::Text(name)) => std::str::from_utf8(name).ok().map(Name::from),
        _ => None,
    };
    let is_known = !content.is_open() && content.array().is_none();

    content.atoms().iter().map(name).collect::<Option<_>>().filter(|_| is_known).unwrap_or_default()
}

fn called(request: &Request<'_>, contract: &str) -> Option<sdk::Called> {
    sdk::called(request.bind.index, request.class?.name(), contract, request.name)
}

fn reach(request: &Request<'_>) -> Reach<Nothing> {
    Reach::Values(request.receiver.iter().chain(&request.arguments).chain(request.named.iter().map(|(_, value)| value)).cloned().collect())
}

fn found<'c>(class: &'c Class, name: &str) -> Option<(&'c Class, &'static Method)> {
    let own = class.method(name).ok().flatten();
    let name = own.as_ref().map_or(name, |method| &method.name);
    if name == CONSTRUCTOR {
        return sdk::method(&format!("{}::{name}", class.name())).map(|method| (class, method));
    }
    let is_library = |method: &Rc<class::Method>| {
        method.flags.is_abstract || class.name().starts_with(LOGGERS) || LIBRARIES.iter().any(|library| method.scope.class.starts_with(library))
    };
    if !own.as_ref().is_none_or(is_library) {
        return None;
    }
    let parents = std::iter::successors(class.parent.as_deref(), |class| class.parent.as_deref());
    let mut owners = std::iter::once(class).chain(parents).chain(class.interfaces.iter().map(|interface| &**interface));

    owners.find_map(|owner| Some((owner, sdk::method(&format!("{}::{name}", owner_name(owner)))?)))
}

fn owner_name(owner: &Class) -> &str {
    if CONTEXTS.contains(&&**owner.name()) { "Temporal\\Workflow" } else { owner.name() }
}
