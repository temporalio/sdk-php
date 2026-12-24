#[derive(Clone, Debug)]
pub enum Hint {
    Name(String),
    Nullable(Box<Hint>),
    Union(Vec<Hint>),
    Object,
    Generic(String, Vec<Hint>),
    Shape(Vec<(String, Hint)>),
    Other,
}
