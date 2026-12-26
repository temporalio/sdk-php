use crate::kind::Kind;

const RETURN_A_LOOP_OVER_A_MAP: [&str; 3] = ["maps.All", "maps.Keys", "maps.Values"];

pub fn kind_of_a_construct(name: &str) -> Option<Kind> {
    match name {
        "go statement" | "channel send" | "channel receive" | "channel range" => {
            Some(Kind::Scheduler)
        }
        "map range" => Some(Kind::Order),
        _ => is_a_loop_over_a_map(name).then_some(Kind::Order),
    }
}

fn is_a_loop_over_a_map(name: &str) -> bool {
    let outer = name.split_once(':').map(|(outer, _)| outer);
    outer.is_some_and(|outer| RETURN_A_LOOP_OVER_A_MAP.contains(&outer))
}
