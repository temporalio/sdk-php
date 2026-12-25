use super::super::class::{ENVIRONMENT, PURE, RANDOM, SETTING, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["bcmath", "calendar", "decimal", "gmp"],
    functions: Rows {
        other: Some(PURE),
        rows: &[
            (SETTING, &["bcadd", "bccomp", "bcdiv", "bcdivmod", "bcmod", "bcmul", "bcpow", "bcpowmod", "bcsqrt", "bcsub"]),
            (RANDOM, &["gmp_random_bits", "gmp_random_range"]),
            (SHARED_STATE, &["gmp_random_seed"]),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["GMP_MPIR_VERSION", "GMP_VERSION"])] },
};
