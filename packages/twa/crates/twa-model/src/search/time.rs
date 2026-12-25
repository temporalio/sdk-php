use std::time::{Duration, Instant};

const PART_OF_A_SEARCH: u32 = 2;

#[derive(Debug)]
pub struct Time(Instant);

impl Time {
    pub fn of_a_class(limit: Duration) -> Self {
        Self(Instant::now() + limit)
    }

    pub fn left(&self) -> Duration {
        self.0.saturating_duration_since(Instant::now())
    }

    pub fn seconds_of_a_search(&self) -> u64 {
        (self.left() / PART_OF_A_SEARCH).as_secs().max(1)
    }
}
