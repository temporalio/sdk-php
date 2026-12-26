pub type Block = Vec<Node>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OperationId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ScopeId(pub usize);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct LabelId(pub usize);

#[derive(Clone, Debug)]
pub struct Workflow {
    pub place: Place,
    pub body: Block,
    pub handlers: Vec<Handler>,
    pub operations: Vec<Operation>,
}

#[derive(Clone, Debug)]
pub struct Handler {
    pub name: String,
    pub place: Place,
    pub kind: HandlerKind,
    pub messages: usize,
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
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    Activity,
    ChildWorkflow,
    Timer,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ErrorKind {
    Failure,
    Cancel,
    Own,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    All,
    Any,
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
        is_detached: bool,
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
    Throw,
    ThrowAgain,
    Try(Try),
    Write(Vec<String>),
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
