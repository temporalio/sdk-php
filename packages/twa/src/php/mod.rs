mod classes;
mod effects;
mod facts;

pub use classes::{is_php_class, is_php_data};
pub use effects::{ENVIRONMENT, INPUT_OUTPUT, NETWORK, OUTPUT, PROCESS, RANDOM, SHARED_STATE, SLEEP, WALL_CLOCK};
pub use facts::facts;
