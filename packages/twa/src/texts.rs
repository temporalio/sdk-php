use crate::graph::Place;
use crate::php::Source;
use std::collections::HashMap;

pub struct Texts(HashMap<String, Vec<String>>);

impl Texts {
    pub fn of(sources: &[Source]) -> Self {
        let own = sources.iter().filter(|source| !source.is_of_a_package());
        let lines = |source: &Source| {
            let text = String::from_utf8_lossy(&source.text);
            text.lines().map(|line| line.trim().to_string()).collect()
        };
        Self(
            own.map(|source| (source.name.clone(), lines(source)))
                .collect(),
        )
    }

    pub fn line(&self, place: &Place) -> &str {
        let lines = self.0.get(&*place.file);
        lines
            .and_then(|lines| lines.get(place.line as usize - 1))
            .map_or("", String::as_str)
    }
}
