mod all;
mod any;
mod map;
mod race;
mod reduce;
mod reject;
mod resolve;
mod some;

use super::method::Method;
use crate::sdk::takes::Take;

pub(super) use {all::ALL, any::ANY, race::RACE, reject::REJECT, resolve::RESOLVE};

pub(super) const METHODS: &[Method] = &[ALL, ANY, map::MAP, RACE, reduce::REDUCE, REJECT, RESOLVE, some::SOME];

fn promised() -> Take {
    Take::Row(super::internal::PROMISED, vec![Take::Parameter(0)])
}
