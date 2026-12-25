use crate::api::getters;
use crate::api::given::Given;
use crate::api::kinds::{self, Permitted, Shape, TIMEOUTS};
use crate::api::limits::{Limits, Operation};
use crate::api::observed::Observed;
use crate::ast::{At, Expr, Node};
use crate::compiler::{Compiler, Missing, OPAQUE};
use crate::error::{Error, Result};
use crate::routine::Frame;
use crate::tla;
use crate::types::Kind as TypeKind;
use indexmap::{IndexMap, IndexSet};
use std::collections::BTreeSet;
use std::rc::Rc;

pub const NAMESPACE: &str = "Temporal\\Exception\\Failure\\";
pub const CLASSES: [&str; 10] = [
    "Temporal\\Exception\\Failure\\ActivityFailure",
    "Temporal\\Exception\\Failure\\ApplicationFailure",
    "Temporal\\Exception\\Failure\\CanceledFailure",
    "Temporal\\Exception\\Failure\\ChildWorkflowFailure",
    "Temporal\\Exception\\Failure\\NexusOperationFailure",
    "Temporal\\Exception\\Failure\\ServerFailure",
    "Temporal\\Exception\\Failure\\TerminatedFailure",
    "Temporal\\Exception\\Failure\\TimeoutFailure",
    "Temporal\\Internal\\Promise\\Reasons",
    HANDLER_EXCEPTION,
];
pub const HANDLER_EXCEPTION: &str = "Temporal\\Nexus\\Exception\\HandlerException";
const CAUSED: [&str; 4] = [
    "Temporal\\Exception\\Failure\\ApplicationFailure",
    "Temporal\\Exception\\Failure\\ServerFailure",
    "Temporal\\Exception\\Failure\\TimeoutFailure",
    HANDLER_EXCEPTION,
];
const START_TO_CLOSE: i64 = 1;
const SCHEDULE_TO_START: i64 = 2;
const GIVE: &str = r#"the option "failures" with the class of the failure, for example {"failures": {"pay": [{"class": "TimeoutFailure"}]}}"#;
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Kind {
    pub class: &'static str,
    pub message: Option<String>,
    pub name: Option<String>,
    pub timeout: Option<i64>,
    pub non_retryable: Option<bool>,
    pub previous: Option<Box<Self>>,
    pub need: Option<String>,
    pub doubts: Doubts,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Doubts {
    kind: Option<String>,
    detail: Option<String>,
    retry: Option<String>,
    cause: Option<String>,
}

#[derive(Clone, Copy)]
pub enum Read {
    Kind,
    Detail,
    Retry,
    Cause,
}

type IsA<'a> = &'a dyn Fn(&str, &str) -> Result<bool>;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Questions {
    pub classes: BTreeSet<String>,
    pub exact_classes: BTreeSet<String>,
    pub getters: BTreeSet<String>,
    pub shown: BTreeSet<String>,
    pub causes: bool,
    pub throws_causes: bool,
    pub causes_of_thrown: bool,
}

fn message(operation: Operation, timeout: i64) -> Option<String> {
    match operation {
        Operation::Activity if timeout == 3 => None,
        Operation::Activity => timeout_name(timeout).map(|name| format!("activity {name} timeout")),
        Operation::Local => Some("deadline exceeded".into()),
        Operation::Child => Some("Child workflow timeout".into()),
        Operation::Nexus => Some("operation timed out".into()),
        Operation::External => None,
    }
}

fn application(non_retryable: bool) -> Kind {
    Kind { class: "ApplicationFailure", non_retryable: Some(non_retryable), ..Kind::default() }
}

fn timeout(number: i64, message: Option<String>) -> Kind {
    Kind { class: "TimeoutFailure", message, timeout: Some(number), ..Kind::default() }
}

fn plain(class: &'static str) -> Kind {
    let non_retryable = (class == "ServerFailure").then_some(true);
    let previous = matches!(class, "ActivityFailure" | "ChildWorkflowFailure" | "NexusOperationFailure").then(|| Box::new(application(true)));

    Kind { class, non_retryable, previous, ..Kind::default() }
}

fn possible(limits: &Limits) -> Vec<Kind> {
    let kind = |Permitted { shape, need }| {
        let kind = match shape {
            Shape::Application(non_retryable) => application(non_retryable),
            Shape::Timeout(number) => timeout(number, message(limits.operation, number)),
            Shape::Plain(class) => plain(class),
        };

        Kind { need, ..kind }
    };

    kinds::permitted(limits).into_iter().map(kind).collect()
}

fn rethrown(limits: &Limits) -> Vec<Kind> {
    if matches!(limits.operation, Operation::Activity | Operation::Local | Operation::External) {
        return vec![];
    }
    let known = possible(limits);
    let timeouts = TIMEOUTS.iter().map(|(number, _)| timeout(*number, None));

    timeouts.chain([plain("ServerFailure"), plain("HandlerException")]).filter(|kind| known.iter().all(|other| other.class != kind.class)).collect()
}

fn code_of(operation: Operation) -> &'static str {
    match operation {
        Operation::Activity | Operation::Local => "The code of the activity",
        Operation::Child => "The code of the child workflow",
        Operation::Nexus => "The code of the Nexus handler",
        Operation::External => "The server",
    }
}

impl Kind {
    fn full_class(&self) -> String {
        if self.class == "HandlerException" { HANDLER_EXCEPTION.into() } else { format!("{NAMESPACE}{}", self.class) }
    }

    fn with_causes(&self) -> Vec<Self> {
        let causes = match self.class {
            "ApplicationFailure" => vec![application(false), application(true), plain("CanceledFailure")],
            "TimeoutFailure" => vec![application(false), timeout(1, None)],
            "HandlerException" | "ServerFailure" => vec![application(false), application(true)],
            _ => vec![],
        };

        causes.into_iter().map(|cause| Self { previous: Some(Box::new(cause)), ..self.clone() }).collect()
    }

    fn reason(&self) -> Option<String> {
        let article = if self.class.starts_with('A') { "An" } else { "A" };
        let kind = self.timeout.map_or_else(String::new, |timeout| format!(" of type {timeout}"));

        self.need.as_ref().map(|need| format!("{article} {}{kind} needs {need}", self.class))
    }

    fn doubted(self, given: &Given, is_class_known: bool, operation: Operation) -> Self {
        let kind = self.reason().filter(|_| !is_class_known);
        let detail = self.reason().filter(|_| !is_class_known || self.timeout.is_some() && given.kind.is_none());
        let decided = |what: &str| format!("{} decides {what}", code_of(operation));
        let retry = self.non_retryable.filter(|_| given.non_retryable.is_none()).map(|_| kind.clone().unwrap_or_else(|| decided("isNonRetryable()")));
        let cause = self.previous.as_ref().map(|_| decided("the cause of this failure"));

        Self { doubts: Doubts { kind, detail, retry, cause }, ..self }
    }

    fn accepts(&self, given: &Given) -> bool {
        let is_named = |name: &String| self.class != "TimeoutFailure" || self.timeout == Some(timeout_number(name));

        given.class.as_ref().is_none_or(|class| class == self.class)
            && (given.kind.is_none() || matches!(self.class, "ApplicationFailure" | "TimeoutFailure") && given.kind.as_ref().is_none_or(is_named))
            && given.non_retryable.is_none_or(|value| self.class == "ApplicationFailure" && self.non_retryable == Some(value))
    }

    fn filled(&self, given: &Given) -> Self {
        let mut kind = self.clone();
        if self.class == "ApplicationFailure" || given.class.is_some() {
            kind.message = given.message.clone().or(kind.message);
        }
        if self.class == "ApplicationFailure" {
            kind.name.clone_from(&given.kind);
        }

        kind
    }

    fn fields(&self, getters: &BTreeSet<String>) -> Vec<(&'static str, String)> {
        let asks = |getter: &str| getters.contains(getter);
        let mut fields = vec![];
        if let Some(value) = self.non_retryable.filter(|_| asks("isNonRetryable")) {
            fields.push(("nonRetryable", tla::boolean(value).to_string()));
        }
        if let Some(value) = self.timeout.filter(|_| asks("getTimeoutType")) {
            fields.push(("timeoutType", value.to_string()));
        }
        if asks("getOriginalMessage") && !matches!(self.class, "ActivityFailure" | "ChildWorkflowFailure") {
            fields.push(("originalMessage", self.message.as_ref().map_or_else(|| OPAQUE.into(), |message| tla::string(message))));
        }
        if let (Some(message), Some(name), Some(non_retryable)) = (&self.message, &self.name, self.non_retryable)
            && asks("getMessage")
        {
            fields.push(("text", format!("ApplicationMessage({}, {}, {})", tla::string(name), tla::string(message), tla::boolean(non_retryable))));
        }
        if let Some(name) = self.name.as_ref().filter(|_| asks("getType")) {
            fields.push(("type", tla::string(name)));
        }

        fields
    }

    fn text(&self, questions: &Questions, is_unknown: bool) -> String {
        let previous = self.previous.as_ref().map_or_else(|| "Null".into(), |previous| previous.text(questions, is_unknown));
        let message = self.message.as_ref().map_or_else(|| OPAQUE.into(), |message| tla::string(message));
        let mut fields = self.fields(&questions.getters);
        if is_unknown {
            fields.extend(self.doubts.fields(questions));
        }
        let failure = format!("Throwable({}, {message}, {previous})", tla::string(self.class));

        if fields.is_empty() { failure } else { format!("({} @@ {failure})", tla::record(&fields)) }
    }
}

impl Doubts {
    fn fields(&self, questions: &Questions) -> Vec<(&'static str, String)> {
        let asks = |getter: &str| questions.getters.contains(getter);
        let doubts = [
            (Read::Kind, &self.kind, true),
            (Read::Detail, &self.detail, !questions.getters.is_empty()),
            (Read::Retry, &self.retry, asks("isNonRetryable")),
            (Read::Cause, &self.cause, questions.causes),
        ];

        doubts.into_iter().filter(|(.., is_asked)| *is_asked).filter_map(|(read, reason, _)| Some((read.field(), tla::string(reason.as_ref()?)))).collect()
    }
}

impl Read {
    pub fn of_getter(name: &str) -> Self {
        if name == "isNonRetryable" { Self::Retry } else { Self::Detail }
    }

    fn field(self) -> &'static str {
        match self {
            Self::Kind => "unknownKind",
            Self::Detail => "unknownDetail",
            Self::Retry => "unknownRetry",
            Self::Cause => "unknownCause",
        }
    }
}

pub fn timeout_number(name: &str) -> i64 {
    TIMEOUTS.iter().find(|(_, other)| *other == name).map_or(0, |(number, _)| *number)
}

fn timeout_name(number: i64) -> Option<&'static str> {
    TIMEOUTS.iter().find(|(other, _)| *other == number).map(|(_, name)| *name)
}

impl Questions {
    pub fn each() -> Self {
        Self { exact_classes: CLASSES.map(Into::into).into(), getters: getters::names(), causes: true, ..Self::default() }
    }

    pub fn ask_of_catches<'c>(&mut self, caught: impl Iterator<Item = &'c String>) {
        if self.throws_causes {
            self.causes |= self.causes_of_thrown;
            self.classes.extend(caught.cloned().chain([format!("{NAMESPACE}CanceledFailure")]));
        }
    }

    fn answers(&self, kind: &Kind, is_a: IsA) -> Result<String> {
        let class = kind.full_class();
        let mut answers: Vec<_> = self.exact_classes.iter().map(|tested| (*tested == class).to_string()).collect();
        for tested in &self.classes {
            answers.push(is_a(&class, tested)?.to_string());
        }
        answers.extend(kind.fields(&self.getters).into_iter().map(|(name, value)| format!("{name}={value}")));
        if self.causes {
            let previous = kind.previous.as_ref().map(|previous| self.answers(previous, is_a)).transpose()?;
            answers.push(format!("{previous:?}"));
        }

        Ok(answers.join(" "))
    }

    fn different(&self, kinds: Vec<Kind>, given: &Given, limits: &Limits, is_a: IsA) -> Result<IndexMap<String, Kind>> {
        let is_class_known = given.class.is_some() || kinds.iter().all(|kind| kind.class == kinds[0].class);
        let causes = kinds
            .iter()
            .filter(|_| self.causes && given.class.is_none() && limits.operation != Operation::External)
            .flat_map(Kind::with_causes)
            .collect::<Vec<_>>();
        let mut different = IndexMap::new();
        for kind in kinds.into_iter().chain(causes) {
            different.entry(self.answers(&kind, is_a)?).or_insert_with(|| kind.doubted(given, is_class_known, limits.operation));
        }

        Ok(different)
    }

    pub fn worlds(&self, given: &Given, limits: &Limits, is_a: IsA) -> Result<Vec<String>> {
        Ok(self.texts(&self.different(accepted(given, limits), given, limits, is_a)?))
    }

    pub fn lost_worlds(&self, limits: &Limits, is_a: IsA) -> Result<Vec<String>> {
        Ok(self.texts(&self.different(lost(limits), &a_timeout(), limits, is_a)?))
    }

    fn texts(&self, different: &IndexMap<String, Kind>) -> Vec<String> {
        different.values().map(|kind| kind.text(self, different.len() > 1)).collect()
    }

    pub fn world_of(&self, observed: &Observed, failures: &[Given], limits: &Limits, is_a: IsA) -> Result<Option<String>> {
        let limits = &limits.of_any_implementation();
        let lost = observed.is_lost.then(|| (a_timeout(), lost(limits)));
        let listed = failures.iter().filter(|given| observed.is_listed(given)).map(|given| (given.clone(), accepted(given, limits)));
        for (given, kinds) in lost.into_iter().chain(listed) {
            let Some(kind) = kinds.iter().find(|kind| observed.has_kind(kind)).cloned() else { continue };
            let previous = observed.previous.as_ref().map(|cause| Box::new(cause.kind()));
            let different = self.different(kinds, &given, limits, is_a)?;
            if let Some(kind) = different.get(&self.answers(&Kind { previous, ..kind }, is_a)?) {
                return Ok(Some(kind.text(self, different.len() > 1)));
            }
        }

        Ok(None)
    }
}

fn a_timeout() -> Given {
    Given { class: Some("TimeoutFailure".into()), ..Given::default() }
}

fn lost(limits: &Limits) -> Vec<Kind> {
    let kinds: Vec<_> = accepted(&a_timeout(), limits).into_iter().filter(|kind| kind.timeout != Some(SCHEDULE_TO_START)).collect();

    if kinds.is_empty() { vec![timeout(START_TO_CLOSE, message(limits.operation, START_TO_CLOSE))] } else { kinds }
}

pub fn assumption(limits: &Limits) -> Option<String> {
    let kinds = kinds::permitted(limits);
    if kinds.iter().any(|kind| kind.need.is_none()) {
        return None;
    }
    let needs: Vec<_> = kinds
        .into_iter()
        .filter(|kind| matches!(kind.shape, Shape::Application(_)))
        .filter_map(|kind| kind.need)
        .collect::<IndexSet<_>>()
        .into_iter()
        .collect();

    Some(format!("An ApplicationFailure needs {}.", needs.join(", or ")))
}

fn accepted(given: &Given, limits: &Limits) -> Vec<Kind> {
    let limits = &if given.is_open() { limits.clone() } else { limits.of_any_implementation() };
    if limits.operation == Operation::Child && given.is_a_failed_start() {
        return vec![application(false).filled(given)];
    }
    let named = given.class.iter().flat_map(|_| rethrown(limits));

    possible(limits).into_iter().chain(named).filter(|kind| kind.accepts(given)).map(|kind| kind.filled(given)).collect()
}

pub fn impossible(name: &str, given: &Given, limits: &[Limits]) -> String {
    let mut classes: Vec<&str> = vec![];
    for kind in limits.iter().flat_map(possible) {
        if !classes.contains(&kind.class) {
            classes.push(kind.class);
        }
    }

    format!(
        "The operation {name} cannot fail with {}. Its options and the server permit these classes: {}. A timeout needs the option that sets it and that ends first.",
        given.text(),
        classes.join(", ")
    )
}

pub(crate) struct Asked<'a> {
    pub expression: &'a Expr,
    pub failure: &'a str,
    pub text: String,
    pub answer: &'a str,
    pub read: Read,
}

pub(crate) fn notice(compiler: &mut Compiler, asked: &Asked, frame: &Rc<Frame>) -> Result<()> {
    let Asked { expression, failure, text, answer, read } = asked;
    let at = &expression.at;
    let kind = compiler.types.of(expression, &frame.environment)?;
    let is_parameter =
        matches!(&expression.node, Node::Variable(name) if frame.environment.function.parameters.iter().any(|parameter| parameter.name == *name));
    if kind.kind != TypeKind::Throwable || matches!(read, Read::Kind) && kind.class.is_some() && !is_parameter {
        return Ok(());
    }
    if compiler.pure && compiler.guesses.is_none() {
        return Err(Error::at(at, "Unsupported read of an unknown failure in a condition"));
    }
    compiler.allow_choices();
    let missing = Missing { give: GIVE.into(), site: compiler.site_of(&[expression], &frame.environment) };
    let doubt = tla::string(read.field());
    let place = compiler.choice_place(text, &missing, at);
    let choice = format!("([event |-> \"choice\", answer |-> {answer}, reason |-> {failure}.{}] @@ {place})", read.field());
    if compiler.pure {
        compiler.note_kind_read(format!("(IF IsUnknown({failure}, {doubt}) THEN <<{choice}>> ELSE <<>>)"));
        return Ok(());
    }
    let state = compiler.state();

    compiler.step(&format!("IF IsUnknown({failure}, {doubt}) THEN Noticed({state}, {choice}) ELSE {state}"), at)
}

pub(crate) fn of_a_local_activity(compiler: &mut Compiler, name: &str, at: &At) -> Option<(&'static str, String)> {
    if !compiler.types.fails(name) {
        return None;
    }
    compiler.allow_choices();
    compiler.ask_thrown_causes();
    let missing = Missing { give: GIVE.into(), site: None };

    Some(("place", compiler.choice_place(&format!("the class of the failure of {name}"), &missing, at)))
}

pub(crate) fn thrown(compiler: &mut Compiler, expression: &Expr, failure: &str, frame: &Rc<Frame>) -> Result<()> {
    if compiler.types.of(expression, &frame.environment)?.class.is_some() {
        return Ok(());
    }
    compiler.ask_thrown_causes();
    let text = format!("the class of {}", compiler.source_text(expression));

    notice(compiler, &Asked { expression, failure, text, answer: &format!("{failure}.class"), read: Read::Kind }, frame)
}

pub(crate) fn cause(compiler: &mut Compiler, expression: &Expr, failure: &str, frame: &Rc<Frame>) -> Result<()> {
    match compiler.types.of(expression, &frame.environment)?.class.as_deref() {
        None => compiler.ask_causes(),
        Some(class) if CAUSED.contains(&class) => compiler.ask_causes(),
        Some(class) if compiler.project.is_a(CAUSED[0], class)? => compiler.ask_causes_of_thrown(),
        Some(_) => return Ok(()),
    }
    let text = format!("{}->getPrevious() === null", compiler.source_text(expression));

    notice(compiler, &Asked { expression, failure, text, answer: &format!("({failure}.previous = Null)"), read: Read::Cause }, frame)
}

pub(crate) fn reads(compiler: &mut Compiler, name: &str) -> Option<(&'static str, String)> {
    let reads = compiler.take_kind_reads();
    if reads.is_empty() {
        return None;
    }
    let name = format!("{name}_reads");
    compiler.add_condition(&name, reads.join(" \\o "));

    Some(("reads", tla::string(&name)))
}
