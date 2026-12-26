use super::line::Shown;
use super::steps::Row;

pub struct New<'c> {
    pub first: Shown<'c>,
    pub count: usize,
    pub sources: Vec<String>,
}

pub struct Described<'c> {
    pub method: &'c str,
    pub way: Vec<Row>,
    pub sources: Vec<String>,
}

pub fn counted(lines: Vec<Shown>) -> Vec<(Shown, usize)> {
    let mut counted: Vec<(Shown, usize)> = vec![];
    for shown in lines {
        let mut before = counted.iter_mut();
        match before.find(|(other, _)| other.line.is_equal(shown.line)) {
            Some((_, count)) => *count += 1,
            None => counted.push((shown, 1)),
        }
    }
    counted
}

pub fn add_new<'c>(groups: &mut Vec<New<'c>>, shown: Shown<'c>, count: usize) {
    let source = shown.source();
    let mut before = groups.iter_mut();
    let is_equal =
        |group: &&mut New| group.count == 1 && shown.has_the_description_of(&group.first);
    match before.find(is_equal).filter(|_| count == 1) {
        Some(group) => group.sources.push(source),
        None => groups.push(New {
            first: shown,
            count,
            sources: vec![source],
        }),
    }
}

pub fn add_described<'c>(groups: &mut Vec<Described<'c>>, shown: Shown<'c>, method: &'c str) {
    let source = shown.source();
    let way = shown.path.way;
    let mut before = groups.iter_mut();
    match before.find(|group| group.method == method && group.way == way) {
        Some(group) => group.sources.push(source),
        None => groups.push(Described {
            method,
            way,
            sources: vec![source],
        }),
    }
}

impl Described<'_> {
    pub fn title(&self, colour: &str) -> String {
        let count = self.sources.len();
        let lines = if count == 1 { "line" } else { "lines" };
        format!(
            "    {count} {colour} {lines}, described in {}\n",
            self.method
        )
    }
}
