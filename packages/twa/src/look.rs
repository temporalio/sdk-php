use crate::graph::{CallId, FunctionId, Spread, Undecided};
use crate::lines::{Line, Lines};
use crate::program::Program;
use std::collections::{BTreeMap, BTreeSet};

pub struct Look<'p> {
    pub spread: Spread<'p>,
    pub below: BTreeMap<FunctionId, BTreeSet<CallId>>,
    pub undecided: Vec<Line>,
    pub red: Vec<Line>,
}

impl<'p> Look<'p> {
    pub fn new(program: &'p Program, spread: Spread<'p>) -> Self {
        let graph = &program.graph;
        let search = Undecided {
            spread: &spread,
            is_own: |function| program.is_own(function),
        };
        let lines = Lines {
            graph,
            possible: &spread.possible,
            texts: &program.texts,
        };
        let below = |(root, rows): (&FunctionId, &BTreeSet<FunctionId>)| {
            let calls = rows.iter().flat_map(|row| search.calls_below(*row));
            (*root, calls.collect())
        };
        let below: BTreeMap<_, BTreeSet<_>> = program.workflows.roots.iter().map(below).collect();
        let calls: BTreeSet<_> = below.values().flatten().copied().collect();
        let mut undecided = BTreeMap::<_, Vec<_>>::new();
        let mut red = BTreeMap::<_, Vec<_>>::new();
        for call in calls {
            let site = graph.call(call).site;
            let causes = search.causes(call);
            if spread.is_red(call) {
                red.entry(site)
                    .or_default()
                    .push((call, spread.red_causes(call)));
            } else if !causes.is_empty() {
                undecided.entry(site).or_default().push((call, causes));
            }
        }
        let undecided = undecided.values().map(|rows| lines.line(rows)).collect();
        let red = red.values().map(|rows| lines.line(rows)).collect();
        Self {
            spread,
            below,
            undecided,
            red,
        }
    }
}
