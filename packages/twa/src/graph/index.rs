use super::{Call, CallId, FunctionId};

pub struct Index {
    starts: Vec<u32>,
    calls: Vec<CallId>,
}

impl Index {
    pub fn new(
        functions: usize,
        calls: &[Call],
        functions_of: impl Fn(&Call) -> Vec<FunctionId>,
    ) -> Self {
        let mut pairs = vec![];
        for (row, call) in calls.iter().enumerate() {
            pairs.extend(
                functions_of(call)
                    .into_iter()
                    .map(|function| (function, CallId::new(row))),
            );
        }
        pairs.sort_unstable();
        let mut starts = vec![0; functions + 1];
        for (function, _) in &pairs {
            starts[function.row() + 1] += 1;
        }
        for row in 0..functions {
            starts[row + 1] += starts[row];
        }
        Self {
            starts,
            calls: pairs.into_iter().map(|(_, call)| call).collect(),
        }
    }

    pub fn of(&self, function: FunctionId) -> &[CallId] {
        &self.calls[self.starts[function.row()] as usize..self.starts[function.row() + 1] as usize]
    }
}
