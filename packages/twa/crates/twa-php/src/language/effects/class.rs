use twa_ir::effect::Read;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Class {
    Reads(&'static [Read]),
    NotKnown(&'static str),
}

pub const PURE: Class = Class::Reads(&[]);
pub const CLOCK: Class = Class::Reads(&[Read::Clock]);
pub const PAUSE: Class = Class::Reads(&[Read::Pause]);
pub const RANDOM: Class = Class::Reads(&[Read::Random]);
pub const INPUT: Class = Class::Reads(&[Read::Input]);
pub const OUTPUT: Class = Class::Reads(&[Read::Output]);
pub const ENVIRONMENT: Class = Class::Reads(&[Read::Environment]);
pub const SHARED_STATE: Class = Class::Reads(&[Read::SharedState]);
pub const TIME_ZONE: Class = Class::Reads(&[Read::TimeZone]);
pub const SETTING: Class = Class::Reads(&[Read::Setting]);
