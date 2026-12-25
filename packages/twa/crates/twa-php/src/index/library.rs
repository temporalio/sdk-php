use super::source::{Origin, Source, Text};

pub struct Library {
    pub absent: &'static str,
    pub files: Vec<(&'static str, &'static str)>,
}

impl Library {
    pub fn sources(&self) -> impl Iterator<Item = Source> {
        self.files.iter().map(|(path, text)| Source { path: (*path).into(), text: Text::Embedded(text), origin: Origin::Library })
    }
}
