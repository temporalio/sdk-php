use super::effects::nothing;
use super::method::{Form, Method};

const fn level(name: &'static str) -> Method {
    Method::new(name, |_| nothing(), Form::Value(|_| "Null".into()))
}

pub(super) const METHODS: &[Method] = &[
    level("Psr\\Log\\LoggerInterface::alert"),
    level("Psr\\Log\\LoggerInterface::critical"),
    level("Psr\\Log\\LoggerInterface::debug"),
    level("Psr\\Log\\LoggerInterface::emergency"),
    level("Psr\\Log\\LoggerInterface::error"),
    level("Psr\\Log\\LoggerInterface::info"),
    level("Psr\\Log\\LoggerInterface::log"),
    level("Psr\\Log\\LoggerInterface::notice"),
    level("Psr\\Log\\LoggerInterface::warning"),
];
