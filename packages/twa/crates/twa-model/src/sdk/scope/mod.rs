mod cancel;
mod is_cancelled;
mod is_detached;
mod on_cancel;

use super::method::Method;

pub(super) const METHODS: &[Method] = &[cancel::CANCEL, is_cancelled::IS_CANCELLED, is_detached::IS_DETACHED, on_cancel::ON_CANCEL];
