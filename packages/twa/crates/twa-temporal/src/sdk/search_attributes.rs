use super::effects::{declared, instance};
use super::method::Method;
use twa_ir::effect::Effect;
use twa_ir::value::Content;

fn attributes(_: &[Content]) -> Effect {
    instance("Temporal\\Common\\TypedSearchAttributes")
}

pub(super) const METHODS: &[Method] = &[
    Method::value("Temporal\\Common\\TypedSearchAttributes::count", |_| declared("int")),
    Method::value("Temporal\\Common\\TypedSearchAttributes::empty", attributes),
    Method::value("Temporal\\Common\\TypedSearchAttributes::get", |_| declared("mixed")),
    Method::value("Temporal\\Common\\TypedSearchAttributes::hasKey", |_| declared("bool")),
    Method::value("Temporal\\Common\\TypedSearchAttributes::offsetGet", |_| declared("mixed")),
    Method::value("Temporal\\Common\\TypedSearchAttributes::withUntypedValue", attributes),
    Method::value("Temporal\\Common\\TypedSearchAttributes::withValue", attributes),
    Method::value("Temporal\\Common\\TypedSearchAttributes::withoutValue", attributes),
];
