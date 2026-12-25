use crate::reduction::layer::Layer;

const RECORDS: usize = 1_000_000;

pub struct Sorts(Vec<&'static str>);

impl Sorts {
    pub fn new(layers: &[Layer]) -> Self {
        Self(layers.iter().flat_map(|layer| layer.sorts).copied().collect())
    }

    pub fn names(&self) -> &[&'static str] {
        &self.0
    }

    pub fn link(&self, sort: &str, number: &str) -> String {
        match self.first(sort) {
            0 => number.into(),
            first if number == "0" => first.to_string(),
            first => format!("{first} + {number}"),
        }
    }

    pub fn range(&self, sort: &str) -> String {
        let first = self.first(sort);

        format!("{}..{}", first + 1, first + RECORDS - 1)
    }

    pub fn none(&self) -> String {
        format!("{{{}}}", self.0.iter().map(|sort| self.first(sort).to_string()).collect::<Vec<_>>().join(", "))
    }

    pub fn records() -> usize {
        RECORDS
    }

    fn first(&self, sort: &str) -> usize {
        RECORDS * self.0.iter().position(|name| *name == sort).unwrap_or_else(|| panic!("no layer has the sort {sort}"))
    }
}
