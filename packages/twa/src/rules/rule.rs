use crate::options::Case;
use serde::{Deserialize, Deserializer, Serialize, de};
use serde_json::{Map, Value};

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub given: Option<Case>,
    pub kind: Kind,
}

impl<'de> Deserialize<'de> for Rule {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        let mut fields = Map::deserialize(deserializer)?;
        let given = fields.remove("given").map(serde_json::from_value).transpose().map_err(de::Error::custom)?;
        let kind = serde_json::from_value(Value::Object(fields)).map_err(de::Error::custom)?;

        Ok(Self { given, kind })
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Kind {
    Always(Expression),
    Never(Expression),
    When { condition: Expression, then: Expression },
    Eventually(Expression),
    LeadsTo { from: Expression, to: Expression },
    Reachable(Expression),
    Step { from: Expression, to: Expression },
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub enum Expression {
    Status(String),
    Finished,
    Started(Call),
    Completed(Call),
    Failed(Call),
    Cancelled(Call),
    Executed(Call),
    Calls(Call),
    CalledWith {
        name: String,
        arguments: Vec<Value>,
    },
    Open(Call),
    Received(Call),
    SentSignals(Sent),
    AcceptedUpdates(Call),
    RejectedUpdates(Call),
    CompletedUpdates(Call),
    FailedUpdates(Call),
    UpdateResults(Returned),
    Result(Vec<String>),
    Property(Vec<String>),
    Continuation(Vec<String>),
    Query(Call),
    Value(Value),
    Equals(Box<Expression>, Box<Expression>),
    Less(Box<Expression>, Box<Expression>),
    Greater(Box<Expression>, Box<Expression>),
    Not(Box<Expression>),
    And(Vec<Expression>),
    Or(Vec<Expression>),
    Implies(Box<Expression>, Box<Expression>),
    OneOf(Vec<Expression>),
    #[serde(skip)]
    OpenOperation,
    #[serde(skip)]
    HandlerRunning,
    #[serde(skip)]
    PhpError,
    #[serde(skip)]
    CancelRequested,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(from = "Written", into = "Written")]
pub struct Call {
    pub name: String,
    pub arguments: Option<Vec<Value>>,
}

impl From<Written> for Call {
    fn from(written: Written) -> Self {
        match written {
            Written::Name(name) => Self { name, arguments: None },
            Written::Narrowed(Narrowed { name, arguments }) => Self { name, arguments: Some(arguments) },
        }
    }
}

impl From<&str> for Call {
    fn from(name: &str) -> Self {
        Self { name: name.into(), arguments: None }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
pub(super) enum Written {
    Name(String),
    Narrowed(Narrowed),
}

impl From<Call> for Written {
    fn from(call: Call) -> Self {
        match call.arguments {
            None => Self::Name(call.name),
            Some(arguments) => Self::Narrowed(Narrowed { name: call.name, arguments }),
        }
    }
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Narrowed {
    pub(super) name: String,
    pub(super) arguments: Vec<Value>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(untagged)]
pub enum Sent {
    Name(String),
    Narrowed(Signal),
}

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Signal {
    pub name: String,
    pub arguments: Option<Vec<Value>>,
    pub child: Option<String>,
    pub workflow: Option<String>,
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Returned {
    pub name: String,
    pub arguments: Option<Vec<Value>>,
    pub result: Value,
}

impl Sent {
    pub fn signal(&self) -> Signal {
        match self {
            Self::Name(name) => Signal { name: name.clone(), ..Signal::default() },
            Self::Narrowed(signal) => signal.clone(),
        }
    }
}
