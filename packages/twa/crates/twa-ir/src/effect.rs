use crate::graph::Name;
use crate::value::Content;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Read {
    Clock,
    Pause,
    Random,
    Input,
    Output,
    Environment,
    SharedState,
    TimeZone,
    Setting,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Value(Content),
    Later { class: Name, value: Content },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Writes {
    Nothing,
    First,
    Given,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Throws {
    Nothing,
    Any,
    Classes(Vec<Name>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Effect {
    pub result: Outcome,
    pub writes: Writes,
    pub throws: Throws,
    pub calls: bool,
    pub sends: Option<Name>,
    pub reads: Vec<Read>,
    pub can_read: Vec<Read>,
    pub returns: bool,
    pub is_assumed: bool,
}

impl Effect {
    pub fn unknown(result: Content) -> Self {
        Self {
            result: Outcome::Value(result),
            writes: Writes::Given,
            throws: Throws::Any,
            calls: true,
            sends: None,
            reads: vec![],
            can_read: vec![],
            returns: true,
            is_assumed: true,
        }
    }

    pub fn pure(result: Content) -> Self {
        Self { writes: Writes::Nothing, throws: Throws::Nothing, calls: false, is_assumed: false, ..Self::unknown(result) }
    }

    pub fn calling<'a>(result: Content, callbacks: impl IntoIterator<Item = &'a Content>) -> Self {
        let is_known = callbacks.into_iter().all(Content::is_known_callable);

        Self { calls: true, throws: if is_known { Throws::Nothing } else { Throws::Any }, ..Self::pure(result) }
    }

    pub fn is_pure(&self) -> bool {
        matches!(self.result, Outcome::Value(_))
            && self.writes == Writes::Nothing
            && !self.calls
            && self.sends.is_none()
            && self.reads.is_empty()
            && self.returns
    }
}

impl Throws {
    pub fn content(&self) -> Option<Content> {
        match self {
            Self::Nothing => None,
            Self::Any => Some(Content::any_of(crate::value::Kinds::OBJECT)),
            Self::Classes(classes) => {
                let mut content = Content::default();
                for class in classes {
                    content.join(&Content::instance(class.clone()), &mut vec![]);
                }

                Some(content)
            }
        }
    }
}
