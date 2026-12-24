mod check;
mod compile;
mod counted;
mod expression;
mod message;
mod names;
mod rule;
mod unknown;

pub use check::{Check, Test, Verdict, or_guessed};
pub use compile::{compile, initial, queried};
pub use counted::{describe, label};
pub use expression::{FINISHED, LEFT_OPEN, is_any, one_of};
pub use message::{BOUND_ADVICE, Failure, MESSAGES_ADVICE, choice_text, guessed, possible, stopped, undelivered, unfinished, unproven, unviolated};
pub use names::Names;
pub use rule::{Call, Expression, Kind, Returned, Rule};
pub use unknown::{UNKNOWN_VALUE_ACTION, unknown_value};

const STEP_END: &str = "]_(DeliveryProgress(state))";
pub const OPERATIONS_BOUND: &str = "before the bound maxOperations";

pub fn exists(test: &str) -> String {
    format!("(\\E id \\in DOMAIN state.operations : {test})")
}
