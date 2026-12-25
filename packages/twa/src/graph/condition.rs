use super::ParameterId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Condition {
    Always,
    WhenRed(Vec<ParameterId>),
}

impl Condition {
    pub const NEVER: Self = Self::WhenRed(vec![]);

    pub fn and(self, other: Self) -> Self {
        match (self, other) {
            (Self::Always, condition) | (condition, Self::Always) => condition,
            (Self::WhenRed(mut parameters), Self::WhenRed(others)) => {
                parameters.retain(|parameter| others.contains(parameter));
                Self::WhenRed(parameters)
            }
        }
    }

    pub fn or(self, other: Self) -> Self {
        match (self, other) {
            (Self::Always, _) | (_, Self::Always) => Self::Always,
            (Self::WhenRed(mut parameters), Self::WhenRed(others)) => {
                parameters.extend(others);
                Self::WhenRed(parameters)
            }
        }
    }
}
