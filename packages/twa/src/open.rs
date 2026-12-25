#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Open {
    Limit,
    NoProgress,
    Operations,
    Messages,
    Loops,
}
