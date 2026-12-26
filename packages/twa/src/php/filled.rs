use super::defaults::DefaultValue;
use mago_word::Word;

#[derive(Debug, Default)]
pub struct Filled {
    pub positions: u32,
    pub names: Vec<Word>,
    pub can_have_more: bool,
}

impl Filled {
    pub fn positions(positions: usize) -> Self {
        Self {
            positions: positions as u32,
            ..Self::default()
        }
    }

    pub fn omits(&self, default: &DefaultValue) -> bool {
        default.position >= self.positions && !self.names.contains(&default.parameter)
    }
}
