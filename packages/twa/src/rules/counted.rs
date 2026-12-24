use super::check::Test;
use super::rule::{Call, Expression, Returned};
use serde_json::Value;

impl Test {
    pub fn atoms(&self) -> Vec<&Expression> {
        let mut atoms = vec![];
        match self {
            Self::Always(test) | Self::Eventually(test) | Self::Exists { test, .. } => test.atoms(&mut atoms),
            Self::LeadsTo(from, to) | Self::Step(from, to) => {
                from.atoms(&mut atoms);
                to.atoms(&mut atoms);
            }
            Self::Finishes => {}
        }
        let mut unique: Vec<&Expression> = vec![];
        for atom in atoms {
            if unique.iter().all(|other| describe(other) != describe(atom)) {
                unique.push(atom);
            }
        }

        unique
    }

    pub fn unreached(&self) -> Option<Value> {
        match self {
            Self::Exists { test, .. } | Self::Eventually(test) | Self::LeadsTo(_, test) => serde_json::to_value(test).ok(),
            _ => None,
        }
    }
}

impl Expression {
    fn atoms<'a>(&'a self, atoms: &mut Vec<&'a Expression>) {
        match self {
            Self::Equals(left, right) | Self::Less(left, right) | Self::Greater(left, right) | Self::Implies(left, right) => {
                left.atoms(atoms);
                right.atoms(atoms);
            }
            Self::Not(test) => test.atoms(atoms),
            Self::And(items) | Self::Or(items) | Self::OneOf(items) => items.iter().for_each(|item| item.atoms(atoms)),
            Self::Value(_) => {}
            atom => atoms.push(atom),
        }
    }
}

pub fn label(call: &Call) -> String {
    match &call.arguments {
        Some(arguments) => format!("{}{}", call.name, Value::Array(arguments.clone())),
        None => call.name.clone(),
    }
}

pub fn describe(atom: &Expression) -> String {
    let call = |word: &str, call: &Call| match &call.arguments {
        Some(arguments) => format!("{word}({}, {})", call.name, Value::Array(arguments.clone())),
        None => format!("{word}({})", call.name),
    };
    match atom {
        Expression::Status(_) => "status".into(),
        Expression::Finished => "finished".into(),
        Expression::Started(item) => call("started", item),
        Expression::Completed(item) => call("completed", item),
        Expression::Failed(item) => call("failed", item),
        Expression::Cancelled(item) => call("cancelled", item),
        Expression::Executed(item) => call("executed", item),
        Expression::Calls(item) => call("calls", item),
        Expression::SentSignals(sent) => {
            let signal = sent.signal();
            let arguments = signal.arguments.map(|arguments| Value::Array(arguments).to_string());
            let parts = [
                Some(signal.name),
                arguments,
                signal.child.map(|child| format!("child {child}")),
                signal.workflow.map(|workflow| format!("workflow {workflow}")),
            ];
            format!("sentSignals({})", parts.into_iter().flatten().collect::<Vec<_>>().join(", "))
        }
        Expression::Open(item) => call("open", item),
        Expression::Received(item) => call("received", item),
        Expression::AcceptedUpdates(item) => call("acceptedUpdates", item),
        Expression::RejectedUpdates(item) => call("rejectedUpdates", item),
        Expression::CompletedUpdates(item) => call("completedUpdates", item),
        Expression::FailedUpdates(item) => call("failedUpdates", item),
        Expression::CalledWith { name, arguments } => call("calledWith", &Call { name: name.clone(), arguments: Some(arguments.clone()) }),
        Expression::UpdateResults(Returned { name, arguments: Some(arguments), result }) => {
            format!("updateResults({name}, {}, {result})", Value::Array(arguments.clone()))
        }
        Expression::UpdateResults(Returned { name, arguments: None, result }) => format!("updateResults({name}, {result})"),
        Expression::Result(path) => [&["result".to_string()], path.as_slice()].concat().join("."),
        Expression::Property(path) => path.join("."),
        Expression::Continuation(path) => [&["continuation".to_string()], path.as_slice()].concat().join("."),
        Expression::Query(item) => call("query", item),
        Expression::OpenOperation => "open operation".into(),
        Expression::HandlerRunning => "running handler".into(),
        Expression::PhpError => "PHP error".into(),
        Expression::CancelRequested => "cancellation request".into(),
        other => serde_json::to_string(other).unwrap_or_default(),
    }
}
