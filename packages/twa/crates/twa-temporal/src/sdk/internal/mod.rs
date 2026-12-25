mod client_call;
mod diff;
mod interval;
mod main;
mod promised;
mod throw;

use super::method::Method;

pub use client_call::CLIENT_CALL;
pub(super) use interval::{INTERVAL, INTERVAL_FIELDS, INTERVAL_ROWS};
pub(super) use promised::PROMISED;
pub(super) use throw::THROW;

pub(super) const METHODS: &[Method] = &[
    client_call::CLIENT_CALL_ROW,
    diff::DIFF,
    interval::ASSERT,
    interval::PARSE,
    interval::PART,
    interval::SECONDS,
    interval::TOTAL_MICROSECONDS,
    interval::TOTAL_MILLISECONDS,
    interval::TOTAL_SECONDS,
    main::MAIN,
    promised::PROMISED_ROW,
    throw::THROW_ROW,
];
