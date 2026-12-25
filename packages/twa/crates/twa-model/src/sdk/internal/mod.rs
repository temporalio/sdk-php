mod interval;
mod main;
mod options;
mod promised;
mod throw;

use super::method::Method;

pub(super) use interval::{INTERVAL, INTERVAL_FIELDS, INTERVAL_ROWS, TIME_LIMIT};
pub(super) use options::{ATTEMPTS, NEXUS_CANCELLATION, NO_LIMIT, SERVICE, WAITS};
pub(super) use promised::PROMISED;
pub(super) use throw::THROW;

pub(super) const METHODS: &[Method] = &[
    interval::ASSERT,
    interval::PARSE,
    interval::PART,
    interval::SECONDS,
    interval::TIME_LIMIT_ROW,
    interval::TOTAL_MICROSECONDS,
    interval::TOTAL_MILLISECONDS,
    interval::TOTAL_SECONDS,
    main::MAIN,
    options::ATTEMPTS_ROW,
    options::DIFF,
    options::NEXUS_CANCELLATION_ROW,
    options::NO_LIMIT_ROW,
    options::SERVICE_ROW,
    options::WAITS_ROW,
    promised::PROMISED_ROW,
    throw::THROW_ROW,
];
