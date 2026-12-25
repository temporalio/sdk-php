mod form;
mod layer;
mod pass;
#[path = "../../runtime/scheduler.rs"]
mod scheduler;
#[path = "../../runtime/server.rs"]
mod server;
#[path = "../../runtime/value.rs"]
mod value;

pub use pass::Fact;

use layer::Layer;

pub const NONE: &str = "---- MODULE Reduction ----\nSmall(s) == s\n====\n";
pub const FILES: [(&str, &str); 3] = [
    ("SchedulerList.tla", include_str!("../../runtime/SchedulerList.tla")),
    ("ServerList.tla", include_str!("../../runtime/ServerList.tla")),
    ("Facts.tla", include_str!("../checks/Facts.tla")),
];
const LAYERS: [Layer; 3] = [scheduler::LIST, server::LIST, value::LIST];

pub fn reduction(facts: &[Fact]) -> String {
    pass::module(&LAYERS, facts, "SchedulerList, ServerList, Facts")
}
