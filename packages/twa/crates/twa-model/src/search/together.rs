use super::answer::Answer;
use std::collections::BTreeMap;

pub struct Together {
    pub found: BTreeMap<String, u64>,
    pub rest: Answer,
}
