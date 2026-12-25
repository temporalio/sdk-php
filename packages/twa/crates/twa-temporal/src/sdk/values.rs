use super::effects::declared;
use super::method::Method;

pub(super) const METHODS: &[Method] = &[
    Method::value("Temporal\\DataConverter\\ValuesInterface::getValue", |_| declared("mixed")),
    Method::value("Temporal\\DataConverter\\ValuesInterface::isEmpty", |_| declared("bool")),
];
