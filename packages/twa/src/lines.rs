use crate::baseline::Entry;
use crate::graph::{CallId, Cause, FunctionId, Graph, Mark, Marks, Place, origin};
use crate::names::without_positions;
use crate::texts::Texts;

const FOREIGN_VALUE: &str = "the called value comes from a different function";

pub struct Line {
    pub rows: Vec<CallId>,
    pub place: Place,
    pub red_targets: Vec<String>,
    pub entry: Entry,
}

impl Line {
    pub fn has_only_red_targets_of(&self, entry: &Entry) -> bool {
        let mut targets = self.red_targets.iter();
        targets.all(|target| entry.possible.contains(target))
    }
}

pub type Row = (CallId, Vec<Cause>);

pub struct Lines<'a> {
    pub graph: &'a Graph,
    pub possible: &'a Marks,
    pub texts: &'a Texts,
}

impl Lines<'_> {
    pub fn line(&self, rows: &[Row]) -> Line {
        let call = self.graph.call(rows[0].0);
        let caller = self.graph.function(call.caller);
        let file = caller.place.as_ref().map(|place| place.file.clone());
        let place = Place {
            file: file.unwrap_or_default(),
            line: call.line,
        };
        let causes = || {
            let rows = rows.iter();
            rows.flat_map(|(call, causes)| causes.iter().map(move |cause| (*call, *cause)))
        };
        let unknown = rows
            .iter()
            .map(|(call, _)| self.graph.call(*call).target.unknown);
        let red_targets = sorted(causes().filter_map(|(_, cause)| self.red_target(cause)));
        let mut possible = red_targets.clone();
        possible.extend(sorted(unknown.flatten().map(str::to_string)));
        if possible.is_empty() {
            possible = sorted(causes().filter_map(|(call, cause)| self.reason(call, cause)));
        }
        Line {
            rows: rows.iter().map(|(call, _)| *call).collect(),
            red_targets,
            entry: Entry {
                file: place.file.to_string(),
                function: self.name(call.caller),
                line: self.texts.line(&place).to_string(),
                calls: without_positions(&call.name),
                possible,
                count: 1,
            },
            place,
        }
    }

    fn red_target(&self, cause: Cause) -> Option<String> {
        match cause {
            Cause::Called(_, link) | Cause::Given { given: link, .. } => {
                (link.mark == Mark::Red).then(|| self.name(link.function))
            }
            Cause::Here(_) | Cause::Infected => None,
        }
    }

    fn reason(&self, id: CallId, cause: Cause) -> Option<String> {
        let origin = origin(self.graph, self.possible, cause)?;
        let reason = origin.reason.unwrap_or(FOREIGN_VALUE);
        Some(if origin.call == id {
            reason.to_string()
        } else {
            let function = self.name(self.graph.call(origin.call).caller);
            format!("{function}: {reason}")
        })
    }

    fn name(&self, function: FunctionId) -> String {
        without_positions(&self.graph.function(function).name)
    }
}

fn sorted(texts: impl Iterator<Item = String>) -> Vec<String> {
    let mut texts: Vec<_> = texts.collect();
    texts.sort();
    texts.dedup();
    texts
}
