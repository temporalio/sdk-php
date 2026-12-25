use super::effects::declared;
use super::method::Method;

pub(super) const METHODS: &[Method] = &[
    Method::unknown("Temporal\\DataConverter\\ValuesInterface::getValue", |_| declared("mixed")),
    Method::unknown("Temporal\\DataConverter\\ValuesInterface::isEmpty", |_| declared("bool")),
];
