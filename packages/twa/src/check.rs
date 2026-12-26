use crate::baseline::{ByHand, Entry, Review, by_hand, counted, review};
use crate::graph::{CallId, Colour, FunctionId, RedWays, Undecided, Way, spread, spread_without};
use crate::lines::Line;
use crate::look::Look;
use crate::php::Project;
use crate::temporal::Workflows;
use crate::texts::Texts;
use std::collections::BTreeSet;

pub struct Check<'p> {
    pub project: &'p Project,
    pub workflows: Workflows,
    pub look: Look<'p>,
    pub infected: &'p [FunctionId],
    red: Vec<Line>,
    valid: Vec<Entry>,
}

pub struct Answers<'l> {
    pub by_hand: ByHand<'l>,
    pub review: Review<'l>,
    pub roots: Vec<Root<'l>>,
}

pub struct Root<'l> {
    pub function: FunctionId,
    pub row: FunctionId,
    pub colour: Colour,
    pub new: Vec<&'l Line>,
    pub red: Vec<RedLine<'l>>,
}

pub struct RedLine<'l> {
    pub line: &'l Line,
    pub way: Way,
}

impl<'p> Check<'p> {
    pub fn new(
        project: &'p Project,
        workflows: Workflows,
        infected: &'p [FunctionId],
        texts: &Texts,
        entries: &[Entry],
    ) -> Self {
        let graph = &project.graph;
        let look = Look::new(project, &workflows, texts, spread(graph, infected));
        let red = look.red.clone();
        let entries = entries.iter().filter(|entry| entry.is_by_hand());
        let by_hand = by_hand(&red, entries.cloned().collect());
        let trusted = rows_of(&by_hand.trusted);
        let valid = by_hand.valid;
        let look = if trusted.is_empty() {
            look
        } else {
            let spread = spread_without(graph, infected, trusted);
            Look::new(project, &workflows, texts, spread)
        };
        Self {
            project,
            workflows,
            look,
            infected,
            red,
            valid,
        }
    }

    pub fn entries(&self) -> Vec<Entry> {
        let undecided = self.look.undecided.iter().map(|line| &line.entry);
        counted(undecided.chain(&self.valid).cloned())
    }

    pub fn answers(&self, entries: Vec<Entry>) -> Answers<'_> {
        let (of_user, entries) = entries.into_iter().partition(Entry::is_by_hand);
        let review = review(&self.look.undecided, &self.look.red, entries);
        Answers {
            by_hand: by_hand(&self.red, of_user),
            roots: self.roots(&review),
            review,
        }
    }

    fn roots<'l>(&'l self, review: &Review<'l>) -> Vec<Root<'l>> {
        let spread = &self.look.spread;
        let search = Undecided {
            spread,
            is_own: |function| self.project.is_own(function),
        };
        let red_ways = RedWays {
            spread,
            is_own: |function| self.project.is_own(function),
        };
        let possible = search.possible_without(self.infected, &rows_of(&review.trusted));
        let roots = self.workflows.roots.iter();
        let roots = roots.filter_map(|(function, rows)| {
            let colour = |row: &FunctionId| spread.colour_with(&possible, *row);
            let (colour, row) = rows.iter().map(|row| (colour(row), *row)).min()?;
            let below = &self.look.below[function];
            let is_below = |line: &&Line| line.rows.iter().any(|call| below.contains(call));
            let ways = red_ways.to_last_calls(rows);
            let red = self.red.iter().filter_map(|line| {
                let ways = line.rows.iter().filter_map(|call| ways.get(call));
                let way = ways.min_by_key(|way| way.len())?.clone();
                Some(RedLine { line, way })
            });
            Some(Root {
                function: *function,
                row,
                colour,
                new: review.new.iter().copied().filter(is_below).collect(),
                red: red.collect(),
            })
        });
        roots.collect()
    }
}

fn rows_of(lines: &[&Line]) -> BTreeSet<CallId> {
    lines.iter().flat_map(|line| &line.rows).copied().collect()
}
