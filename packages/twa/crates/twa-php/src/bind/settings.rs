use super::Bind;
use crate::language::Setting;
use twa_ir::effect::{Effect, Read, Throws};
use twa_ir::graph::Row;
use twa_ir::value::Content;

impl Bind<'_> {
    pub fn is_lasting(&self, row: &Row) -> bool {
        !Setting::ALL.into_iter().any(|setting| setting.is_used(row) && self.index.is_written(setting))
    }

    pub(super) fn with_settings(&self, effect: Effect, row: &Row, operands: &[Content]) -> Effect {
        let read: Vec<_> = Setting::ALL.into_iter().filter(|setting| setting.is_read(row, operands) && self.index.is_written(*setting)).collect();
        if read.is_empty() {
            return effect;
        }
        let throws = if read.iter().any(|setting| setting.can_fail(row)) { Throws::Any } else { effect.throws };
        let with_setting = |reads: Vec<Read>| reads.into_iter().filter(|read| *read != Read::Setting).chain([Read::Setting]).collect();

        Effect { throws, reads: with_setting(effect.reads), can_read: with_setting(effect.can_read), ..effect }
    }
}
