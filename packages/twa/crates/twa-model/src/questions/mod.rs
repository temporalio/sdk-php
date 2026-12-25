mod asked;
mod dropped_promise;
mod effects;
mod environment;
mod found;
mod influence;
mod lost_message;
mod package;
mod process_end;
mod registered;
mod replayed;
mod shared_state;
mod side_effect;
mod stale_lock;
mod unbound_handler;
mod waits;

use twa_ir::effect::Read;
use twa_ir::engine::ContextId;

pub use asked::Asked;
pub use found::Found;
pub use registered::Target;
pub use unbound_handler::Foreign;

pub type Globals<'a> = &'a dyn Fn(&str) -> Option<(String, Option<Read>)>;
pub type Packages<'a> = &'a dyn Fn(ContextId) -> bool;

pub fn found(asked: &Asked, globals: Globals<'_>, foreign: Foreign<'_>, packages: Packages<'_>) -> Vec<Found> {
    let found = [
        effects::found(asked, packages),
        environment::found(asked, globals),
        process_end::found(asked),
        shared_state::found(asked, globals),
        dropped_promise::found(asked),
        replayed::found(asked),
        lost_message::found(asked),
        stale_lock::found(asked),
        unbound_handler::found(asked, foreign),
    ];

    found.into_iter().flatten().collect()
}
