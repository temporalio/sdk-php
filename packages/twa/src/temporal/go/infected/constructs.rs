use crate::kind::Kind;

pub fn kind_of_a_construct(name: &str) -> Option<Kind> {
    match name {
        "go statement" | "channel send" | "channel receive" | "channel range" => {
            Some(Kind::Scheduler)
        }
        "map range" => Some(Kind::Order),
        _ => None,
    }
}
