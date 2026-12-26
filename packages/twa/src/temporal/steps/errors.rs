use crate::model::tree::{ErrorId, ErrorKind};
use crate::php::Families;
use std::collections::{BTreeMap, BTreeSet};

pub const ACTIVITY_FAILURE: &str = "Temporal\\Exception\\Failure\\ActivityFailure";
pub const CHILD_FAILURE: &str = "Temporal\\Exception\\Failure\\ChildWorkflowFailure";
pub const NEXUS_FAILURE: &str = "Temporal\\Exception\\Failure\\NexusOperationFailure";
pub const MESSAGE_FAILURE: &str = "Temporal\\Exception\\Failure\\ApplicationFailure";
pub const EACH_ONE_FAILED: &str = "Temporal\\Internal\\Promise\\Reasons";
pub const NOT_KNOWN: &str = "";
const CANCEL: &str = "Temporal\\Exception\\Failure\\CanceledFailure";
const ANY_ERROR: &str = "Throwable";
const ANY_EXCEPTION: &str = "Exception";
const ERROR_OF_PHP: &str = "Error";

pub struct Errors<'p> {
    families: &'p Families,
    raised: BTreeSet<String>,
    catches: BTreeSet<Vec<String>>,
    numbers: BTreeMap<String, usize>,
    pub count: usize,
    pub has_changed: bool,
}

impl<'p> Errors<'p> {
    pub fn new(families: &'p Families) -> Self {
        Self {
            families,
            raised: BTreeSet::new(),
            catches: BTreeSet::new(),
            numbers: BTreeMap::new(),
            count: 0,
            has_changed: false,
        }
    }

    pub fn raise(&mut self, class: &str) -> ErrorKind {
        if self.is_a_cancel(class) {
            return ErrorKind::Cancel;
        }
        ErrorKind::Error(self.raise_failure(class))
    }

    pub fn raise_failure(&mut self, class: &str) -> ErrorId {
        self.has_changed |= self.raised.insert(class.to_string());
        ErrorId(self.numbers.get(class).copied().unwrap_or_default())
    }

    pub fn catch(&mut self, classes: &[String]) -> Vec<ErrorKind> {
        self.has_changed |= self.catches.insert(classes.to_vec());
        let numbers = self.numbers.iter();
        let numbers = numbers.filter(|(class, _)| self.takes(classes, class) == Some(true));
        let numbers: BTreeSet<_> = numbers.map(|(_, number)| *number).collect();
        let kinds = numbers.into_iter();
        let kinds = kinds.map(|number| ErrorKind::Error(ErrorId(number)));
        let cancel = self.takes(classes, CANCEL) == Some(true);
        let cancel = cancel.then_some(ErrorKind::Cancel);
        cancel.into_iter().chain(kinds).collect()
    }

    pub fn takes(&self, classes: &[String], class: &str) -> Option<bool> {
        let answers = classes
            .iter()
            .map(|expected| match (expected.as_str(), class) {
                (ANY_ERROR, _) => Some(true),
                (_, NOT_KNOWN) => None,
                (ANY_EXCEPTION, class) => Some(!self.is_an_error_of_php(class)),
                (expected, class) => self.families.is_a(class, expected),
            });
        let answers: BTreeSet<_> = answers.collect();
        if answers.contains(&Some(true)) {
            Some(true)
        } else if answers.contains(&None) {
            None
        } else {
            Some(false)
        }
    }

    pub fn is_an_error_of_php(&self, class: &str) -> bool {
        self.families.is_a(class, ERROR_OF_PHP) == Some(true)
    }

    pub fn number(&mut self) {
        let mut groups: BTreeMap<Vec<Option<bool>>, usize> = BTreeMap::new();
        let mut numbers = BTreeMap::new();
        for class in &self.raised {
            let catches = self.catches.iter();
            let answers = catches.map(|classes| self.takes(classes, class)).collect();
            let next = groups.len();
            numbers.insert(class.clone(), *groups.entry(answers).or_insert(next));
        }
        self.count = groups.len().max(1);
        self.numbers = numbers;
        self.has_changed = false;
    }

    fn is_a_cancel(&self, class: &str) -> bool {
        class.eq_ignore_ascii_case(CANCEL)
    }
}
