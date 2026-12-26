#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Question {
    LostOperation,
    RunningHandler,
    CancelledCleanup,
}

pub const QUESTIONS: [Question; 3] = [
    Question::LostOperation,
    Question::RunningHandler,
    Question::CancelledCleanup,
];

impl Question {
    pub fn invariant(self) -> &'static str {
        match self {
            Self::LostOperation => "NoOperationIsLost",
            Self::RunningHandler => "NoHandlerRuns",
            Self::CancelledCleanup => "EachCleanupStarts",
        }
    }
}
