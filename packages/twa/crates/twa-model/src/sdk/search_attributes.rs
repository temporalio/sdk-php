use super::effects::{declared, instance};
use super::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

fn attributes(_: &[Content]) -> Effect {
    instance("Temporal\\Common\\TypedSearchAttributes")
}

pub(super) const METHODS: &[Method] = &[
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::count", |_| declared("int")),
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::empty", attributes),
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::get", |_| declared("mixed")),
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::hasKey", |_| declared("bool")),
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::offsetGet", |_| declared("mixed")),
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::withUntypedValue", attributes),
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::withValue", attributes),
    Method::unknown("Temporal\\Common\\TypedSearchAttributes::withoutValue", attributes),
];
