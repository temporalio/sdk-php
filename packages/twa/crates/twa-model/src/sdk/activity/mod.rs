mod execute;
mod options;
mod stub;
mod untyped;

use super::method::Method;

pub(super) use execute::{EXECUTE_ACTIVITY, takes};

pub(super) const METHODS: &[Method] = &[EXECUTE_ACTIVITY, options::GET_OPTIONS, stub::NEW_ACTIVITY_STUB, stub::NEW_UNTYPED_ACTIVITY_STUB, untyped::EXECUTE];
