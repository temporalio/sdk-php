use std::collections::{BTreeMap, BTreeSet};
use twa_ir::graph::{Constant, Name};
use twa_ir::value::{Content, Kinds, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Activity,
    LocalActivity,
    ChildWorkflow,
    Nexus,
    External,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Attempts {
    Default,
    Unlimited,
    Exactly(i64),
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Limits {
    pub timeouts: BTreeMap<&'static str, Option<BTreeSet<i64>>>,
    pub attempts: Option<BTreeSet<Attempts>>,
    pub final_exceptions: Vec<Option<String>>,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Operation {
    pub kind: Kind,
    pub names: Vec<String>,
    pub result: Option<Name>,
    pub limits: Limits,
}

impl Kind {
    pub const fn timeouts(self) -> &'static [&'static str] {
        match self {
            Self::Activity => &["scheduleToCloseTimeout", "startToCloseTimeout", "heartbeatTimeout", "scheduleToStartTimeout"],
            Self::LocalActivity => &["scheduleToCloseTimeout", "startToCloseTimeout"],
            Self::Nexus => &["scheduleToCloseTimeout", "scheduleToStartTimeout", "startToCloseTimeout"],
            Self::ChildWorkflow => &["workflowExecutionTimeout", "workflowRunTimeout"],
            Self::External => &[],
        }
    }
}

impl Attempts {
    fn of(constant: &Constant) -> Self {
        match constant {
            Constant::Int(count @ 1..) => Self::Exactly(*count),
            Constant::Null => Self::Default,
            _ => Self::Unlimited,
        }
    }
}

impl Limits {
    pub(super) fn of(kind: Kind, timeouts: &[Content], attempts: Option<&Content>, final_exceptions: Option<&Content>) -> Self {
        let milliseconds = |constant: &Constant| if let Constant::Int(milliseconds) = constant { *milliseconds } else { 0 };
        let timeouts = kind.timeouts().iter().copied().zip(timeouts.iter().map(|timeout| each(timeout, milliseconds)));
        let none = Some([0].into());

        Self {
            timeouts: timeouts.filter(|(_, timeout)| *timeout != none).collect(),
            attempts: attempts.map_or(Some([Attempts::Default].into()), |attempts| each(attempts, Attempts::of)),
            final_exceptions: final_exceptions.map_or_else(Vec::new, items),
        }
    }
}

fn each<T: Ord>(content: &Content, value: impl Fn(&Constant) -> T) -> Option<BTreeSet<T>> {
    (!content.is_open()).then(|| content.constants().map(value).collect())
}

fn items(content: &Content) -> Vec<Option<String>> {
    let item = |value: &Value| {
        let content = value.content.without(&Constant::Absent);

        content.single().and_then(|_| texts(&content).pop())
    };
    let known = content.array().into_iter().flat_map(|array| array.values().map(item));
    let unknown = content.kinds().has(Kinds::ARRAY).then_some(None);

    known.chain(unknown).collect()
}

pub fn texts(content: &Content) -> Vec<String> {
    let text = |constant: &Constant| if let Constant::Text(text) = constant { String::from_utf8(text.to_vec()).ok() } else { None };

    content.constants().filter_map(text).collect()
}

pub fn external(names: Vec<String>) -> Operation {
    Operation { kind: Kind::External, names, result: None, limits: Limits::of(Kind::External, &[], None, None) }
}
