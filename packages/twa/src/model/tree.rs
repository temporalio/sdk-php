pub type Block = Vec<Node>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OperationId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LabelId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ErrorId(pub usize);

#[derive(Clone, Debug)]
pub struct Workflow {
    pub place: Place,
    pub body: Block,
    pub handlers: Vec<Handler>,
    pub operations: Vec<Operation>,
    pub errors: usize,
}

#[derive(Clone, Debug)]
pub struct Handler {
    pub name: String,
    pub place: Place,
    pub kind: HandlerKind,
    pub messages: usize,
    pub is_abandoned: bool,
    pub body: Block,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HandlerKind {
    Signal,
    Update,
}

#[derive(Clone, Debug)]
pub struct Operation {
    pub name: String,
    pub kind: OperationKind,
    pub error: ErrorId,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    Activity,
    ChildWorkflow,
    Message,
    Timer,
}

impl OperationKind {
    pub fn is_lost_at_the_end(self) -> bool {
        matches!(self, Self::Activity | Self::ChildWorkflow)
    }

    pub fn can_fail(self) -> bool {
        self != Self::Timer
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ErrorKind {
    Cancel,
    Error(ErrorId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    All,
    Any(ErrorId),
    First,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeKind {
    Attached,
    Detached,
    Reaction,
}

#[derive(Clone, Debug)]
pub struct Node {
    pub place: Place,
    pub action: Action,
}

#[derive(Clone, Debug)]
pub enum Action {
    Start(OperationId),
    Wait(Mode, Vec<OperationId>),
    WaitUntil {
        names: Vec<String>,
        timer: Option<OperationId>,
    },
    WaitForHandlers,
    WaitForUnknown,
    WaitForScope(ScopeId),
    Fork {
        scope: ScopeId,
        kind: ScopeKind,
        body: Block,
    },
    CancelScope(ScopeId),
    Choice {
        condition: Condition,
        branches: Vec<Block>,
    },
    Loop(Block),
    Each {
        condition: Condition,
        body: Block,
    },
    Break(usize),
    Continue(usize),
    Label(LabelId),
    Jump(LabelId),
    Return,
    ContinueAsNew,
    Throw(ErrorKind),
    ThrowAgain,
    Try(Try),
    Write(Vec<String>),
    Learn(Vec<String>),
}

#[derive(Clone, Debug)]
pub struct Condition {
    pub key: String,
    pub names: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct Try {
    pub body: Block,
    pub catches: Vec<Catch>,
    pub finally: Block,
}

#[derive(Clone, Debug)]
pub struct Catch {
    pub kinds: Vec<ErrorKind>,
    pub body: Block,
}
