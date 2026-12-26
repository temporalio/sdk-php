use twa::model::tree::{
    Action, Block, Catch, Condition, ErrorId, ErrorKind, Handler, HandlerKind, LabelId, Mode, Node,
    Operation, OperationId, OperationKind, Place, ScopeId, ScopeKind, Try, Workflow,
};
use twa::model::{Answer, Answers, Checker, PathStep};

pub const FIRST: ErrorId = ErrorId(0);
pub const SECOND: ErrorId = ErrorId(1);
pub const FAILURE: ErrorKind = ErrorKind::Error(FIRST);
pub const OWN: ErrorKind = ErrorKind::Error(SECOND);
pub const EACH_KIND: [ErrorKind; 3] = [FAILURE, ErrorKind::Cancel, OWN];
pub const ANY: Mode = Mode::Any(SECOND);
pub const THROW: Action = Action::Throw(OWN);

pub fn node(line: usize, action: Action) -> Block {
    vec![Node {
        place: Place(line),
        action,
    }]
}

pub fn block(parts: impl IntoIterator<Item = Block>) -> Block {
    parts.into_iter().flatten().collect()
}

pub fn start(line: usize, operation: usize) -> Block {
    node(line, Action::Start(OperationId(operation)))
}

pub fn wait(line: usize, mode: Mode, operations: &[usize]) -> Block {
    let operations = operations.iter().copied().map(OperationId);
    node(line, Action::Wait(mode, operations.collect()))
}

pub fn call(line: usize, operation: usize) -> Block {
    block([start(line, operation), wait(line, Mode::All, &[operation])])
}

pub fn until(line: usize, names: &[&str]) -> Block {
    let names = owned(names);
    node(line, Action::WaitUntil { names, timer: None })
}

pub fn until_or_timer(line: usize, names: &[&str], timer: usize) -> Block {
    let action = Action::WaitUntil {
        names: owned(names),
        timer: Some(OperationId(timer)),
    };
    block([start(line, timer), node(line, action)])
}

pub fn write(line: usize, names: &[&str]) -> Block {
    node(line, Action::Write(owned(names)))
}

pub fn when(line: usize, key: &str, names: &[&str], then: Block) -> Block {
    choice(line, key, names, vec![then, vec![]])
}

pub fn choice(line: usize, key: &str, names: &[&str], branches: Vec<Block>) -> Block {
    let condition = condition(key, names);
    node(
        line,
        Action::Choice {
            condition,
            branches,
        },
    )
}

pub fn each(line: usize, key: &str, names: &[&str], body: Block) -> Block {
    let condition = condition(key, names);
    node(line, Action::Each { condition, body })
}

pub fn endless(line: usize, body: Block) -> Block {
    node(line, Action::Loop(body))
}

pub fn guarded(line: usize, body: Block, catches: Vec<Catch>, finally: Block) -> Block {
    let node_of_try = Try {
        body,
        catches,
        finally,
    };
    node(line, Action::Try(node_of_try))
}

pub fn catch(kinds: &[ErrorKind], body: Block) -> Catch {
    Catch {
        kinds: kinds.to_vec(),
        body,
    }
}

pub fn fork(line: usize, scope: usize, is_detached: bool, body: Block) -> Block {
    let action = Action::Fork {
        scope: ScopeId(scope),
        kind: if is_detached {
            ScopeKind::Detached
        } else {
            ScopeKind::Attached
        },
        body,
    };
    node(line, action)
}

pub fn wait_for_scope(line: usize, scope: usize) -> Block {
    node(line, Action::WaitForScope(ScopeId(scope)))
}

pub fn label(line: usize, label: usize) -> Block {
    node(line, Action::Label(LabelId(label)))
}

pub fn jump(line: usize, label: usize) -> Block {
    node(line, Action::Jump(LabelId(label)))
}

pub fn update(line: usize, name: &str, body: Block) -> Handler {
    Handler {
        name: name.to_string(),
        place: Place(line),
        kind: HandlerKind::Update,
        messages: 1,
        is_abandoned: false,
        body,
    }
}

pub fn signal(line: usize, name: &str, body: Block) -> Handler {
    Handler {
        kind: HandlerKind::Signal,
        ..update(line, name, body)
    }
}

pub fn workflow(operations: &[&str], body: Block) -> Workflow {
    let operations = operations.iter().map(|name| Operation {
        name: name.to_string(),
        kind: if name.starts_with("timer") {
            OperationKind::Timer
        } else {
            OperationKind::Activity
        },
        error: FIRST,
    });
    Workflow {
        place: Place(1),
        body,
        handlers: vec![],
        operations: operations.collect(),
        errors: 2,
    }
}

pub fn answers(workflow: &Workflow) -> Answers {
    let checker = Checker {
        program: env!("CARGO_BIN_EXE_twa").into(),
        largest: 200_000,
    };
    checker.answers(workflow).unwrap()
}

pub fn path(steps: &[(usize, &str)]) -> Vec<PathStep> {
    let steps = steps.iter().map(|(line, event)| PathStep {
        place: Place(*line),
        event: event.to_string(),
    });
    steps.collect()
}

pub fn colours(workflow: &Workflow) -> [&'static str; 3] {
    let answers = answers(workflow);
    [
        &answers.lost_operation,
        &answers.running_handler,
        &answers.cancelled_cleanup,
    ]
    .map(|answer| match answer {
        Answer::None => "none",
        Answer::Possible(_) => "possible",
        Answer::Certain(_) => "certain",
        Answer::TooLarge => "too large",
    })
}

fn condition(key: &str, names: &[&str]) -> Condition {
    Condition {
        key: key.to_string(),
        names: owned(names),
    }
}

fn owned(names: &[&str]) -> Vec<String> {
    names.iter().map(|name| name.to_string()).collect()
}
