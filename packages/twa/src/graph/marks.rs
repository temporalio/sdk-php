use super::{CallId, FunctionId, ParameterId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Red,
    NotKnown,
    Calls(ParameterId),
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

#[derive(Clone, Copy)]
struct Row {
    mark: Mark,
    cause: Cause,
    steps: u32,
}

pub struct Marks {
    rows: Vec<Vec<Row>>,
}

impl Marks {
    pub fn new(functions: usize) -> Self {
        Self {
            rows: vec![vec![]; functions],
        }
    }

    pub fn add(&mut self, link: Link, cause: Cause, steps: u32) {
        self.rows[link.function.row()].push(Row {
            mark: link.mark,
            cause,
            steps,
        });
    }

    pub fn of(&self, function: FunctionId) -> impl Iterator<Item = Link> + '_ {
        self.rows[function.row()].iter().map(move |row| Link {
            function,
            mark: row.mark,
        })
    }

    pub fn has(&self, link: Link) -> bool {
        self.row(link).is_some()
    }

    pub fn cause(&self, link: Link) -> Option<Cause> {
        self.row(link).map(|row| row.cause)
    }

    pub fn steps(&self, link: Link) -> u32 {
        self.row(link).map_or(0, |row| row.steps)
    }

    fn row(&self, link: Link) -> Option<&Row> {
        self.rows[link.function.row()]
            .iter()
            .find(|row| row.mark == link.mark)
    }
}
