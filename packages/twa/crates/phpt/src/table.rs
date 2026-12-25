use crate::result::Outcome;
use std::cmp::Reverse;
use std::collections::BTreeMap;

const GROUPS: [&str; 5] = ["section", "INI", "SKIPIF", "function", "class"];

pub struct Row {
    pub path: String,
    pub outcome: Outcome,
}

pub fn excluded(reasons: &[String]) -> String {
    let mut groups: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for reason in reasons {
        let (group, detail) = reason.split_once(' ').filter(|(group, _)| GROUPS.contains(group)).unwrap_or((reason, ""));
        groups.entry(group).or_default().push(detail);
    }
    let mut text = String::from("| excluded because of | tests | most frequent |\n|---|---:|---|\n");
    for (group, details) in groups {
        text.push_str(&format!("| {group} | {} | {} |\n", details.len(), most_frequent(&details, 8)));
    }

    text
}

pub fn by_folder(rows: &[Row]) -> String {
    let mut folders: BTreeMap<&str, [usize; 5]> = BTreeMap::new();
    let mut total = [0; 5];
    for row in rows {
        let column = match row.outcome {
            Outcome::Equal => 0,
            Outcome::Unknown { .. } => 1,
            Outcome::Wrong { .. } => 2,
            Outcome::Limit(_) => 3,
            Outcome::Panic(_) => 4,
        };
        folders.entry(row.path.rsplit_once('/').map_or("", |(folder, _)| folder)).or_default()[column] += 1;
        total[column] += 1;
    }
    let line = |name: &str, counts: &[usize; 5]| {
        let cells: Vec<_> = counts.iter().map(ToString::to_string).collect();
        format!("| {name} | {} | {} |\n", counts.iter().sum::<usize>(), cells.join(" | "))
    };
    let mut text = String::from("| folder | set | equal | unknown | wrong | limit | panic |\n|---|---:|---:|---:|---:|---:|---:|\n");
    text.push_str(&line("all", &total));
    text.extend(folders.iter().map(|(name, counts)| line(name, counts)));

    text
}

pub fn by_kind(rows: &[Row]) -> String {
    let mut kinds: BTreeMap<&str, Vec<&str>> = BTreeMap::new();
    for row in rows {
        if let Outcome::Unknown { kind, reason, .. } = &row.outcome {
            kinds.entry(kind).or_default().push(reason);
        }
    }
    let mut kinds: Vec<_> = kinds.into_iter().collect();
    kinds.sort_by_key(|(_, reasons)| Reverse(reasons.len()));
    let mut text = String::from("| node kind | unknown | most frequent reasons |\n|---|---:|---|\n");
    for (kind, reasons) in kinds {
        text.push_str(&format!("| {kind} | {} | {} |\n", reasons.len(), most_frequent(&reasons, 5)));
    }

    text
}

pub fn lines(rows: &[Row]) -> String {
    let mut text = String::new();
    for Row { path, outcome } in rows {
        let line = match outcome {
            Outcome::Equal => format!("equal\t{path}\n"),
            Outcome::Unknown { line, kind, reason, begins } => {
                let note = if *begins { "" } else { "\tthe text before this place is wrong" };
                format!("unknown\t{path}:{line}\t{kind}\t{reason}{note}\n")
            }
            Outcome::Wrong { line, expected, printed } => format!("wrong\t{path}\tline {line} of the output\texpected: {expected}\tprinted: {printed}\n"),
            Outcome::Limit(reason) => format!("limit\t{path}\t{reason}\n"),
            Outcome::Panic(message) => format!("panic\t{path}\t{message}\n"),
        };
        text.push_str(&line);
    }

    text
}

fn most_frequent(details: &[&str], limit: usize) -> String {
    let mut counts: BTreeMap<&str, usize> = BTreeMap::new();
    for detail in details.iter().filter(|detail| !detail.is_empty()) {
        *counts.entry(detail).or_default() += 1;
    }
    let mut counts: Vec<_> = counts.into_iter().collect();
    counts.sort_by_key(|(_, count)| Reverse(*count));

    counts.iter().take(limit).map(|(detail, count)| format!("{detail} {count}")).collect::<Vec<_>>().join(", ")
}
