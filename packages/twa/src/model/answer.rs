use super::path::PathStep;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Answers {
    pub lost_operation: Answer,
    pub running_handler: Answer,
    pub cancelled_cleanup: Answer,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    None,
    Possible(Vec<PathStep>),
    Certain(Vec<PathStep>),
    TooLarge,
}
