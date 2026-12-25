use super::{CallId, FunctionId, ParameterId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Red,
    Grey,
    Calls(ParameterId),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Colour {
    Red,
    Grey,
    Green,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Link {
    pub function: FunctionId,
    pub mark: Mark,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cause {
    Infected,
    Here(CallId),
    Called(CallId, Link),
    Given {
        call: CallId,
        called: Link,
        given: Link,
    },
}

pub struct Marks {
    rows: Vec<Vec<(Mark, Cause)>>,
}

impl Marks {
    pub fn new(functions: usize) -> Self {
        Self {
            rows: vec![vec![]; functions],
        }
    }

    pub fn add(&mut self, function: FunctionId, mark: Mark, cause: Cause) -> bool {
        let is_new = self.cause(function, mark).is_none();
        if is_new {
            self.rows[function.row()].push((mark, cause));
        }
        is_new
    }

    pub fn of(&self, function: FunctionId) -> impl Iterator<Item = Mark> + '_ {
        self.rows[function.row()].iter().map(|(mark, _)| *mark)
    }

    pub fn cause(&self, function: FunctionId, mark: Mark) -> Option<Cause> {
        self.rows[function.row()]
            .iter()
            .find(|(own, _)| *own == mark)
            .map(|(_, cause)| *cause)
    }

    pub fn colour(&self, function: FunctionId) -> Colour {
        if self.cause(function, Mark::Red).is_some() {
            Colour::Red
        } else if self.cause(function, Mark::Grey).is_some() {
            Colour::Grey
        } else {
            Colour::Green
        }
    }
}
