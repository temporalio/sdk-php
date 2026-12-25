use crate::sdk::effects::later;
use crate::sdk::method::Method;

pub(in crate::sdk) const PROMISED: &str = "promises of a list";

pub const PROMISED_ROW: Method = Method::command(PROMISED, |_| later(&[]));
