use super::Target;
use super::index::Index;
use std::sync::Arc;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct FunctionId(u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct CallId(u32);

impl FunctionId {
    pub fn new(row: usize) -> Self {
        Self(row as u32)
    }

    pub fn row(self) -> usize {
        self.0 as usize
    }
}

impl CallId {
    pub fn new(row: usize) -> Self {
        Self(row as u32)
    }

    pub fn row(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Place {
    pub file: Arc<str>,
    pub line: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub place: Option<Place>,
    pub container: Option<FunctionId>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Argument {
    pub position: u32,
    pub value: Target,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Call {
    pub caller: FunctionId,
    pub site: u32,
    pub name: String,
    pub line: u32,
    pub target: Target,
    pub arguments: Vec<Argument>,
}

impl Call {
    pub fn argument(&self, position: u32) -> Option<&Target> {
        self.arguments
            .iter()
            .find(|argument| argument.position == position)
            .map(|argument| &argument.value)
    }

    pub fn gives(&self, function: FunctionId) -> bool {
        let mut values = self.arguments.iter().map(|argument| &argument.value);
        values.any(|value| value.functions.contains(&function))
    }

    fn mentions(&self) -> Vec<FunctionId> {
        let values = self.arguments.iter().map(|argument| &argument.value);
        let mut functions: Vec<_> = values
            .chain([&self.target])
            .flat_map(|value| &value.functions)
            .copied()
            .collect();
        functions.sort_unstable();
        functions.dedup();
        functions
    }
}

pub struct Graph {
    functions: Vec<Function>,
    calls: Vec<Call>,
    calls_of: Index,
    callers_of: Index,
}

impl Graph {
    pub fn new(functions: Vec<Function>, calls: Vec<Call>) -> Self {
        let calls_of = Index::new(functions.len(), &calls, |call| vec![call.caller]);
        let callers_of = Index::new(functions.len(), &calls, Call::mentions);
        Self {
            functions,
            calls,
            calls_of,
            callers_of,
        }
    }

    pub fn functions(&self) -> &[Function] {
        &self.functions
    }

    pub fn calls(&self) -> &[Call] {
        &self.calls
    }

    pub fn function(&self, id: FunctionId) -> &Function {
        &self.functions[id.row()]
    }

    pub fn call(&self, id: CallId) -> &Call {
        &self.calls[id.row()]
    }

    pub fn calls_of(&self, function: FunctionId) -> &[CallId] {
        self.calls_of.of(function)
    }

    pub fn calls_at(&self, function: FunctionId, site: u32) -> &[CallId] {
        let calls = self.calls_of(function);
        let Some(first) = calls.first().map(|call| self.call(*call).site) else {
            return &[];
        };
        let start = calls.partition_point(|call| self.call(*call).site - first < site);
        let end = calls.partition_point(|call| self.call(*call).site - first <= site);
        &calls[start..end]
    }

    pub fn callers_of(&self, function: FunctionId) -> &[CallId] {
        self.callers_of.of(function)
    }

    pub fn is_inside(&self, function: FunctionId, outer: FunctionId) -> bool {
        std::iter::successors(Some(function), |inner| self.function(*inner).container)
            .any(|inner| inner == outer)
    }
}
