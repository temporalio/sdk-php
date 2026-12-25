use crate::versions::Versions;

const MAJOR: u32 = 8;
const LAST_PATCH: u32 = u32::MAX;

type Version = [u32; 3];

struct Range {
    first: Version,
    end: Version,
}

pub fn versions(constraint: &str) -> Option<Versions> {
    let mut versions = Versions::NONE;
    for part in constraint.split('|').filter(|part| !part.trim().is_empty()) {
        versions = versions | all_of(part)?;
    }

    Some(versions).filter(|versions| !versions.is_empty())
}

fn all_of(part: &str) -> Option<Versions> {
    if let Some((first, last)) = part.split_once(" - ") {
        let (first, _) = version(first.trim())?;
        let (last, precision) = version(last.trim())?;

        return Some(Range { first, end: if precision == 3 { after(last, 2) } else { after(last, precision - 1) } }.versions());
    }
    let mut versions = Versions::ALL;
    let mut operator = "";
    for word in part.split([' ', ',']).filter(|word| !word.is_empty()) {
        let start = word.find(|character: char| !"<>=!^~".contains(character));
        let Some(start) = start else {
            operator = word;
            continue;
        };
        let own = if start == 0 { std::mem::take(&mut operator) } else { &word[..start] };
        versions = versions & one(own, &word[start..])?;
    }

    Some(versions)
}

fn one(operator: &str, text: &str) -> Option<Versions> {
    if matches!(text, "*" | "x") {
        return Some(Versions::ALL);
    }
    let (own, precision) = version(text)?;
    let is_wild = precision < 3 && text.contains(['*', 'x']);
    let start = [0; 3];
    let last = [u32::MAX; 3];
    let range = match operator {
        "" | "=" | "==" if is_wild => Range { first: own, end: after(own, precision - 1) },
        "" | "=" | "==" => Range { first: own, end: after(own, 2) },
        "^" => Range { first: own, end: after(own, 0) },
        "~" => Range { first: own, end: after(own, precision.saturating_sub(2)) },
        ">=" => Range { first: own, end: last },
        ">" => Range { first: after(own, 2), end: last },
        "<" => Range { first: start, end: own },
        "<=" => Range { first: start, end: after(own, 2) },
        "!=" | "<>" => {
            return Some(if is_wild { Versions::ALL.without(Range { first: own, end: after(own, precision - 1) }.versions()) } else { Versions::ALL });
        }
        _ => return None,
    };

    Some(range.versions())
}

fn version(text: &str) -> Option<(Version, usize)> {
    let text = text.split(['-', '@', '+']).next()?.trim_start_matches('v');
    let mut version = [0; 3];
    let mut precision = 0;
    for part in text.split('.') {
        if matches!(part, "*" | "x") {
            break;
        }
        let number = part.parse().ok()?;
        if let Some(own) = version.get_mut(precision) {
            *own = number;
            precision += 1;
        }
    }

    (precision > 0).then_some((version, precision))
}

fn after(mut version: Version, position: usize) -> Version {
    version[position] = version[position].saturating_add(1);
    version[position + 1..].fill(0);

    version
}

impl Range {
    fn versions(&self) -> Versions {
        Versions::of((Versions::FIRST..=Versions::LAST).filter(|minor| self.first <= [MAJOR, *minor, LAST_PATCH] && self.end > [MAJOR, *minor, 0]))
    }
}
