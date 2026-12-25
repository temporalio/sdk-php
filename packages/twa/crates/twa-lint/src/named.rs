use twa_php::index::Index;
use twa_php::index::missing::Missing;
use twa_temporal::workflow::Workflow;

const NEAR: usize = 2;
const LISTED: std::ops::RangeInclusive<usize> = 1..=6;

pub fn named(index: &Index, class: &str) -> Result<String, String> {
    let name = class.strip_prefix('\\').unwrap_or(class);
    if name.contains('/') {
        return Err(format!("The class name {name} contains forward slashes. Write it with backslashes: {}.", name.replace('/', "\\")));
    }

    match index.class(name) {
        Ok(class) => Ok(class.name().to_string()),
        Err(Missing::Absent(absent)) if *absent == *name => Err(absent_class(name, &workflows(index))),
        Err(_) => Ok(name.into()),
    }
}

fn workflows(index: &Index) -> Vec<String> {
    index.project_classes().into_iter().filter(|class| matches!(Workflow::of(index, class), Ok(Some(_)))).collect()
}

fn absent_class(name: &str, workflows: &[String]) -> String {
    let mut message = format!("The class {name} does not exist.");
    match nearest(name, workflows) {
        Some(other) => message.push_str(&format!(" Change {name} to {other}.")),
        None => message.push_str(" Give the name of a workflow class."),
    }
    if LISTED.contains(&workflows.len()) {
        message.push_str(&format!(" Workflow classes: {}.", workflows.join(", ")));
    }

    message
}

fn nearest<'a>(name: &str, names: &'a [String]) -> Option<&'a String> {
    let near = names.iter().filter(|other| other.len().abs_diff(name.len()) <= NEAR).map(|other| (distance(name, other), other)).min();

    near.filter(|(distance, _)| *distance <= NEAR).map(|(_, other)| other)
}

fn distance(left: &str, right: &str) -> usize {
    let mut row: Vec<_> = (0..=right.len()).collect();
    for byte in left.bytes() {
        let mut previous = row[0];
        row[0] += 1;
        for (index, other) in right.bytes().enumerate() {
            let next = (row[index].min(row[index + 1]) + 1).min(previous + usize::from(!byte.eq_ignore_ascii_case(&other)));
            previous = std::mem::replace(&mut row[index + 1], next);
        }
    }

    row[right.len()]
}
