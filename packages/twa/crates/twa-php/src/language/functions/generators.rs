use super::super::types::Types;
use super::fact::{Fact, row};
use super::when::When::{CanBe, Missing, NoneOf, OfClass};
use twa_ir::effect::Read::{Clock, Random};

pub const ROWS: &[Fact] = &[
    row("mongodb\\bson\\objectid::__construct").can_raise_anything().reads(&[(Missing(0), Random), (Missing(0), Clock)]),
    row("random\\engine\\mt19937::__construct").reads(&[(Missing(0), Random)]).raises(&[(NoneOf(1, &[0, 1]), "ValueError")]),
    row("random\\engine\\pcgoneseq128xslrr64::__construct").reads(&[(Missing(0), Random)]).raises(&[(CanBe(0, Types::TEXT), "ValueError")]),
    row("random\\engine\\xoshiro256starstar::__construct").reads(&[(Missing(0), Random)]).raises(&[(CanBe(0, Types::TEXT), "ValueError")]),
    row("random\\randomizer::__construct").reads(&[(Missing(0), Random), (OfClass(0, "Random\\Engine\\Secure"), Random)]),
];
