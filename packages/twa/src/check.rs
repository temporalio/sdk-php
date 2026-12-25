use crate::graph::{CallId, Colour, FunctionId, Spread, Undecided, spread};
use crate::lines::{Line, Lines};
use crate::php::Project;
use crate::temporal::Workflows;
use crate::texts::Texts;
use std::collections::{BTreeMap, BTreeSet};

pub struct Check<'p> {
    pub project: &'p Project,
    pub workflows: usize,
    pub spread: Spread<'p>,
    pub roots: Vec<Root>,
    pub undecided: Vec<Line>,
}

pub struct Root {
    pub function: FunctionId,
    pub row: FunctionId,
    pub colour: Colour,
    pub below: BTreeSet<CallId>,
}

impl<'p> Check<'p> {
    pub fn new(
        project: &'p Project,
        workflows: &Workflows,
        infected: &[FunctionId],
        texts: &Texts,
    ) -> Self {
        let graph = &project.graph;
        let spread = spread(graph, infected);
        let search = Undecided {
            spread: &spread,
            is_own: |function| project.is_own(function),
        };
        let lines = Lines {
            graph,
            possible: &spread.possible,
            texts,
        };
        let roots = workflows.roots.iter().filter_map(|(function, rows)| {
            let colours = rows.iter().map(|row| (spread.colour(*row), *row));
            let (colour, row) = colours.min()?;
            Some(Root {
                function: *function,
                row,
                colour,
                below: rows
                    .iter()
                    .flat_map(|row| search.calls_below(*row))
                    .collect(),
            })
        });
        let roots: Vec<_> = roots.collect();
        let calls: BTreeSet<_> = roots.iter().flat_map(|root| &root.below).collect();
        let mut undecided = BTreeMap::<_, Vec<_>>::new();
        for call in calls {
            let causes = search.causes(*call);
            if !causes.is_empty() {
                let site = graph.call(*call).site;
                undecided.entry(site).or_default().push((*call, causes));
            }
        }
        let undecided = undecided.values().map(|rows| lines.line(rows)).collect();
        Self {
            project,
            workflows: workflows.count,
            spread,
            roots,
            undecided,
        }
    }
}
