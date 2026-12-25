use crate::sdk::internal::TIME_LIMIT;
use crate::sdk::takes::Take;

pub(super) struct Options {
    position: usize,
    path: &'static [&'static str],
}

impl Options {
    pub fn parameter(position: usize) -> Self {
        Self { position, path: &[] }
    }

    pub fn of_the_stub() -> Self {
        Self { position: 0, path: &["options"] }
    }

    pub fn timeouts(&self, names: &[&'static str]) -> Vec<Take> {
        let timeout = |name: &&'static str| Take::Row(TIME_LIMIT, vec![self.field(&[name]), self.field(&[name, "totalMilliseconds"])]);

        names.iter().map(timeout).collect()
    }

    pub fn field(&self, path: &[&'static str]) -> Take {
        Take::Field(self.position, self.path.iter().chain(path).copied().collect())
    }
}
