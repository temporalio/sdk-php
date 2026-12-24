use std::collections::HashMap;

fn built_in_function(name: &str) -> Option<(&'static str, &'static str)> {
    static NAMES: std::sync::OnceLock<HashMap<&str, (&str, &str)>> = std::sync::OnceLock::new();
    let names = NAMES.get_or_init(|| {
        include_str!("../functions.txt")
            .lines()
            .filter_map(|line| {
                let (signature, references) = line.split_once(" &").unwrap_or((line, ""));
                let (name, result) = signature.split_once(' ')?;
                Some((name, (result, references)))
            })
            .collect()
    });
    names.get(name.to_ascii_lowercase().as_str()).copied()
}

pub fn is_built_in_function(name: &str) -> bool {
    built_in_function(name).is_some()
}

pub fn has_reference_parameter(name: &str) -> bool {
    built_in_function(name).is_none_or(|(_, references)| !references.is_empty())
}

pub fn is_reference_parameter(name: &str, position: usize) -> bool {
    built_in_function(name).is_none_or(|(_, references)| {
        references.split(',').filter(|reference| !reference.is_empty()).any(|reference| match reference.strip_suffix('+') {
            Some(first) => first.parse().is_ok_and(|first: usize| position >= first),
            None => reference.parse() == Ok(position),
        })
    })
}

pub fn built_in_result(name: &str) -> Option<&'static str> {
    built_in_function(name).map(|(result, _)| result)
}
