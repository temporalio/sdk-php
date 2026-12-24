use crate::api::failures::{self, Asked, NAMESPACE, Read};
use crate::api::given::Given;
use crate::ast::{At, Expr, Node};
use crate::compiler::{Compiler, OPAQUE};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::tla;
use crate::types::{Kind, Type};
use indexmap::IndexMap;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;

const SDK_MESSAGES: [&str; 4] = ["ActivityFailure", "ChildWorkflowFailure", "CanceledFailure", "NexusOperationFailure"];
const DETAILS: &str = "Temporal\\DataConverter\\ValuesInterface";

pub struct Getter {
    pub name: &'static str,
    pub classes: &'static [&'static str],
    pub field: &'static str,
    result: fn() -> Type,
}

const fn getter(name: &'static str, classes: &'static [&'static str], field: &'static str, result: fn() -> Type) -> Getter {
    Getter { name, classes, field, result }
}

fn text() -> Type {
    Type::opaque("string")
}

fn number() -> Type {
    Type::opaque("int")
}

const GETTERS: [Getter; 20] = [
    getter("getOriginalMessage", &["TemporalFailure"], "originalMessage", text),
    getter("getType", &["ApplicationFailure"], "type", text),
    getter("isNonRetryable", &["ApplicationFailure", "ServerFailure"], "nonRetryable", || Kind::Bool.into()),
    getter("getTimeoutType", &["TimeoutFailure"], "timeoutType", || Kind::Int.into()),
    getter("getActivityType", &["ActivityFailure"], "activityType", || Kind::String.into()),
    getter("getActivityId", &["ActivityFailure"], "activityId", text),
    getter("getWorkflowType", &["ChildWorkflowFailure"], "workflowType", || Kind::String.into()),
    getter("getExecution", &["ChildWorkflowFailure"], "", || Type::opaque(crate::types::EXECUTION)),
    getter("getNamespace", &["ChildWorkflowFailure"], "", text),
    getter("getInitiatedEventId", &["ChildWorkflowFailure"], "", number),
    getter("getStartedEventId", &["ActivityFailure", "ChildWorkflowFailure"], "", number),
    getter("getScheduledEventId", &["ActivityFailure", "NexusOperationFailure"], "", number),
    getter("getRetryState", &["ActivityFailure", "ChildWorkflowFailure"], "", number),
    getter("getIdentity", &["ActivityFailure"], "", text),
    getter("getDetails", &["ApplicationFailure", "CanceledFailure"], "", || Type::opaque(DETAILS)),
    getter("getLastHeartbeatDetails", &["TimeoutFailure"], "", || Type::opaque(DETAILS)),
    getter("getNextRetryDelay", &["ApplicationFailure"], "", || Type::opaque("DateInterval").or_null()),
    getter("getApplicationErrorCategory", &["ApplicationFailure"], "", || Type::opaque("Temporal\\Exception\\Failure\\ApplicationErrorCategory")),
    getter("getOriginalStackTrace", &["TemporalFailure"], "", || text().or_null()),
    getter("hasOriginalStackTrace", &["TemporalFailure"], "", || Type::opaque("bool")),
];

impl Getter {
    pub fn result(&self, class: Option<&str>, failures: &IndexMap<String, Vec<Given>>) -> Type {
        let mut given = failures.values().flatten();
        let is_exact = match self.name {
            "getType" => given.all(|given| given.class.is_some() && given.kind.is_some()),
            "getOriginalMessage" => has_sdk_message(class) || given.all(|given| given.class.is_some() && given.message.is_some()),
            _ => false,
        };

        if is_exact { Kind::String.into() } else { (self.result)() }
    }

    fn tells_kinds_apart(&self, class: Option<&str>, failures: &IndexMap<String, Vec<Given>>) -> bool {
        !self.result(class, failures).is_opaque() && !(self.name == "getOriginalMessage" && has_sdk_message(class))
    }

    pub fn declares(&self, class: Option<&str>, is_a: impl Fn(&str, &str) -> Result<bool>) -> Result<bool> {
        for declaring in self.classes {
            if let Some(class) = class
                && is_a(class, &format!("{}{declaring}", NAMESPACE))?
            {
                return Ok(true);
            }
        }

        Ok(false)
    }
}

fn has_sdk_message(class: Option<&str>) -> bool {
    class.and_then(|class| class.strip_prefix(NAMESPACE)).is_some_and(|class| SDK_MESSAGES.contains(&class))
}

pub fn names() -> BTreeSet<String> {
    GETTERS.iter().map(|getter| getter.name).chain(["getMessage"]).map(Into::into).collect()
}

pub fn find(name: &str) -> Option<&'static Getter> {
    GETTERS.iter().find(|getter| getter.name.eq_ignore_ascii_case(name))
}

pub fn is_read(node: &Node) -> bool {
    match node {
        Node::Method { name, arguments, .. } => arguments.is_empty() && (find(name).is_some() || name == "getPrevious"),
        _ => false,
    }
}

pub(crate) fn translate(compiler: &mut Compiler, getter: &Getter, owner: &Expr, holder: &Type, frame: &Rc<Frame>, at: &At) -> Result<String> {
    if getter.tells_kinds_apart(holder.class.as_deref(), &compiler.types.options.failures) {
        compiler.ask_getter(getter.name);
    } else {
        compiler.show_getter(getter.name);
    }
    let is_declared = !holder.nullable && getter.declares(holder.class.as_deref(), |class, declaring| compiler.project.is_a(class, declaring))?;
    let mut failure = compiler.expression(owner, frame)?;
    if !is_declared {
        failure = checked(compiler, getter, owner, failure, frame, at)?;
    }
    let is_exact = !compiler.types.failure_getter(getter, holder.class.as_deref()).is_opaque();
    if !is_exact {
        compiler.assume_unknown(&format!("the result of {}()", getter.name), at);
    }
    if getter.field.is_empty() {
        return Ok(OPAQUE.into());
    }
    let value =
        if getter.field == "originalMessage" { format!("OriginalMessage({failure})") } else { format!("Detail({failure}, {})", tla::string(getter.field)) };
    let value = if is_exact { format!("KnownResult({value}, {})", tla::string(getter.name)) } else { value };
    if is_exact {
        let text = format!("{}->{}()", compiler.source_text(owner), getter.name);
        failures::notice(compiler, &Asked { expression: owner, failure: &failure, text, answer: &value, read: Read::of_getter(getter.name) }, frame)?;
    }

    Ok(value)
}

fn checked(compiler: &mut Compiler, getter: &Getter, owner: &Expr, failure: String, frame: &Rc<Frame>, at: &At) -> Result<String> {
    let mut declaring = vec![];
    for class in getter.classes {
        let class = format!("{NAMESPACE}{class}");
        declaring.push(compiler.subclasses(&class));
        compiler.ask_class(&class);
    }
    let text = format!("{} has the method {}()", compiler.source_text(owner), getter.name);
    let declares = |failure: &str| format!("({failure} /= Null /\\ {failure}.class \\in ({}))", declaring.join(" \\cup "));
    if compiler.pure {
        return match compiler.guesses {
            Some(_) => Ok(format!("(IF Assert({}, {}) THEN {failure} ELSE Null)", declares(&failure), tla::string(&no_method(getter)))),
            None => Err(Error::at(at, "Unsupported getter that can fail in a condition")),
        };
    }
    let place = compiler.slot(frame, "failure");
    compiler.store(&place, &failure, at)?;
    let failure = compiler.load(&place);
    let (failed, read) = (compiler.next(frame, at), compiler.next(frame, at));
    compiler.branch(&declares(&failure), &read, &failed, &failed, at)?;
    let failure = compiler.load(&place);
    failures::notice(compiler, &Asked { expression: owner, failure: &failure, text, answer: "FALSE", read: Read::Kind }, frame)?;
    compiler.raise("Error", format!("NoMethod({}, {})", compiler.load(&place), tla::string(getter.name)), frame, at)?;
    compiler.jump(&read, &read, at)?;

    Ok(compiler.load(&place))
}

fn no_method(getter: &Getter) -> String {
    format!("The exception has no method {}(). To check this code, give the option \"engine\": \"run\".", getter.name)
}

pub fn created(values: &HashMap<&str, String>) -> Option<String> {
    let fields = [("originalMessage", "message"), ("type", "type"), ("nonRetryable", "nonRetryable")];
    let known: Vec<_> = fields.into_iter().filter_map(|(field, name)| Some((field, values.get(name)?.clone()))).collect();

    (!known.is_empty()).then(|| tla::record(&known))
}
