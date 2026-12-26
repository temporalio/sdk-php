use crate::graph::Place;
use std::collections::HashMap;

#[derive(Default)]
pub struct Texts(HashMap<String, Vec<String>>);

impl Texts {
    pub fn add(&mut self, file: &str, text: &str) {
        let lines = text.lines().map(|line| line.trim().to_string());
        self.0.insert(file.to_string(), lines.collect());
    }

    pub fn line(&self, place: &Place) -> &str {
        let lines = self.0.get(&*place.file);
        lines
            .and_then(|lines| lines.get(place.line as usize - 1))
            .map_or("", String::as_str)
    }
}
