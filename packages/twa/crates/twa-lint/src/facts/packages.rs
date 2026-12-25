use super::Facts;
use twa_ir::effect::Read;
use twa_ir::questions::Reading;

impl Facts<'_> {
    pub(super) fn stays_in_a_package(&self, reading: &Reading) -> bool {
        let is_value_of_a_package = |reading: &&Reading| gives_a_value(reading.read) && self.is_in_a_package(reading.context);
        let values = || self.answers.reads.found.iter().filter(is_value_of_a_package);
        let left = || self.left_packages.get_or_init(|| self.left(values(), |at| self.is_in_a_package(at.context)));

        is_value_of_a_package(&reading) && !left().has(reading)
    }
}

fn gives_a_value(read: Read) -> bool {
    matches!(read, Read::Clock | Read::Random | Read::Input)
}
