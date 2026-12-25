use super::concrete::{Concrete, Listed};
use super::rows::{Class, Shape, class};
use crate::sdk::{Attempts, Kind};
use crate::world::implementation::{Final, Thrown};
use serde_json::Value;

const HISTORIES: &str = include_str!("histories.json");

fn kind(name: &str) -> Kind {
    match name {
        "Activity" => Kind::Activity,
        "LocalActivity" => Kind::LocalActivity,
        "ChildWorkflow" => Kind::ChildWorkflow,
        "Nexus" => Kind::Nexus,
        _ => panic!("{name}"),
    }
}

fn shape(class: &str, detail: &Value) -> Shape {
    let plain = ["CanceledFailure", "TerminatedFailure", "ServerFailure", "ActivityFailure", "ChildWorkflowFailure", "HandlerException"];
    match class {
        "ApplicationFailure" => Shape::Application(detail.as_bool().unwrap()),
        "TimeoutFailure" => Shape::Timeout(detail.as_i64().unwrap()),
        _ => Shape::Plain(plain.into_iter().find(|own| *own == class).unwrap()),
    }
}

#[test]
fn the_table_permits_the_failure_of_each_history() {
    let histories: Vec<(String, String, Value, Option<i64>, String, Value)> = serde_json::from_str(HISTORIES).unwrap();
    let refused = histories.iter().filter(|(_, name, timeouts, attempts, class_name, detail)| {
        let kind = kind(name);
        let limits = Concrete {
            kind,
            timeouts: kind.timeouts().iter().map(|name| timeouts[name].as_i64().unwrap_or(0) * 1_000).collect(),
            attempts: attempts.map_or(Attempts::Default, Attempts::Exactly),
            listed: Listed::None,
            thrown: Thrown { is_final: Final::Unknown(String::new()), ..Thrown::default() },
        };

        class(shape(class_name, detail), &limits) == Class::Impossible
    });

    assert_eq!(refused.map(|history| &history.0).collect::<Vec<_>>(), Vec::<&String>::new());
}
