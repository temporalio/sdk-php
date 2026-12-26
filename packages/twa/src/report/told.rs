use super::steps::Row;
use std::collections::BTreeSet;

#[derive(Default)]
pub struct ToldSteps {
    of_packages: BTreeSet<Vec<String>>,
    ways_of_method: BTreeSet<Vec<String>>,
}

pub struct Path {
    pub way: Vec<Row>,
    pub line: Vec<Row>,
    pub starts_with_the_head: bool,
}

struct Short {
    text: String,
    end: Option<String>,
}

impl Path {
    pub fn differs_only_in_the_line_of(&self, other: &Self) -> bool {
        let rows = self.line.split_first().zip(other.line.split_first());
        let is_equal = rows.is_some_and(|((row, after), (first, rest))| {
            row.called == first.called && after == rest
        });
        is_equal && self.way == other.way
    }
}

impl ToldSteps {
    pub fn start_a_method(&mut self) {
        self.ways_of_method.clear();
    }

    pub fn path(&mut self, path: &Path) -> Vec<String> {
        let has_no_way = path.way.is_empty();
        let has_a_told_way = has_no_way || self.ways_of_method.contains(&texts(&path.way));
        let mut steps = self.way(&path.way);
        let line = self.short(&path.line);
        let line = match line.as_slice() {
            [Short { end: Some(end), .. }] if path.starts_with_the_head && has_a_told_way => {
                return vec![as_above(end)];
            }
            [Short { end: None, .. }, rest @ ..]
                if path.starts_with_the_head && (has_no_way || rest.is_empty()) =>
            {
                rest
            }
            line => line,
        };
        steps.extend(line.iter().map(Short::shown));
        steps
    }

    pub fn way(&mut self, way: &[Row]) -> Vec<String> {
        let is_told = |length: &usize| self.ways_of_method.contains(&texts(&way[..*length]));
        let told = (2..=way.len()).rev().find(is_told).unwrap_or(0);
        for length in 1..=way.len() {
            self.ways_of_method.insert(texts(&way[..length]));
        }
        let (told, new) = way.split_at(told);
        let mut steps: Vec<_> = told
            .last()
            .map(|row| as_above(&row.called))
            .into_iter()
            .collect();
        steps.extend(self.steps(new));
        steps
    }

    pub fn steps(&mut self, rows: &[Row]) -> Vec<String> {
        self.short(rows).iter().map(Short::shown).collect()
    }

    fn short(&mut self, mut rows: &[Row]) -> Vec<Short> {
        let mut short = vec![];
        while let [row, after @ ..] = rows {
            let of_a_package = after.iter().take_while(|row| !row.is_own).count();
            let (package, own) = after.split_at(of_a_package);
            let is_told = !self.of_packages.insert(texts(package));
            let end = package.last().filter(|_| is_told);
            rows = if end.is_some() { own } else { after };
            short.push(Short {
                text: row.text.clone(),
                end: end.map(|end| end.called.clone()),
            });
        }
        short
    }
}

impl Short {
    fn shown(&self) -> String {
        match &self.end {
            Some(end) => format!("{}, then {}", self.text, as_above(end)),
            None => self.text.clone(),
        }
    }
}

fn as_above(end: &str) -> String {
    format!("as above to {end}")
}

fn texts(rows: &[Row]) -> Vec<String> {
    rows.iter().map(|row| row.text.clone()).collect()
}
