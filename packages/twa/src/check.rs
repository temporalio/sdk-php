use crate::baseline::{Entry, Review, counted, review};
use crate::graph::{CallId, Colour, FunctionId, Spread, Undecided, spread};
use crate::lines::{Line, Lines};
use crate::php::Project;
use crate::temporal::Workflows;
use crate::texts::Texts;
use std::collections::{BTreeMap, BTreeSet};

pub struct Check<'p> {
    pub project: &'p Project,
    pub workflows: Workflows,
    pub spread: Spread<'p>,
    infected: &'p [FunctionId],
    below: BTreeMap<FunctionId, BTreeSet<CallId>>,
    undecided: Vec<Line>,
    red: Vec<Line>,
}

pub struct Root<'l> {
    pub function: FunctionId,
    pub row: FunctionId,
    pub colour: Colour,
    pub new: Vec<&'l Line>,
}

impl<'p> Check<'p> {
    pub fn new(
        project: &'p Project,
        workflows: Workflows,
        infected: &'p [FunctionId],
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
        let below = |(root, rows): (&FunctionId, &BTreeSet<FunctionId>)| {
            let calls = rows.iter().flat_map(|row| search.calls_below(*row));
            (*root, calls.collect())
        };
        let below: BTreeMap<_, BTreeSet<_>> = workflows.roots.iter().map(below).collect();
        let calls: BTreeSet<_> = below.values().flatten().copied().collect();
        let mut undecided = BTreeMap::<_, Vec<_>>::new();
        let mut red = BTreeMap::<_, Vec<_>>::new();
        for call in calls {
            let site = graph.call(call).site;
            let causes = search.causes(call);
            if spread.is_red(call) {
                red.entry(site).or_default().push((call, causes));
            } else if !causes.is_empty() {
                undecided.entry(site).or_default().push((call, causes));
            }
        }
        let undecided = undecided.values().map(|rows| lines.line(rows)).collect();
        let red = red.values().map(|rows| lines.line(rows)).collect();
        Self {
            project,
            workflows,
            spread,
            infected,
            below,
            undecided,
            red,
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        counted(self.undecided.iter().map(|line| line.entry.clone()))
    }

    pub fn review(&self, entries: Vec<Entry>) -> Review<'_> {
        review(&self.undecided, &self.red, entries)
    }

    pub fn roots<'l>(&self, review: &Review<'l>) -> Vec<Root<'l>> {
        let trusted = review.trusted.iter().flat_map(|line| &line.rows);
        let trusted = trusted.copied().collect();
        let search = Undecided {
            spread: &self.spread,
            is_own: |function| self.project.is_own(function),
        };
        let possible = search.possible_without(self.infected, &trusted);
        let roots = self.workflows.roots.iter();
        let roots = roots.filter_map(|(function, rows)| {
            let colour = |row: &FunctionId| self.spread.colour_with(&possible, *row);
            let (colour, row) = rows.iter().map(|row| (colour(row), *row)).min()?;
            let below = &self.below[function];
            let is_below = |line: &&Line| line.rows.iter().any(|call| below.contains(call));
            Some(Root {
                function: *function,
                row,
                colour,
                new: review.new.iter().copied().filter(is_below).collect(),
            })
        });
        roots.collect()
    }
}
