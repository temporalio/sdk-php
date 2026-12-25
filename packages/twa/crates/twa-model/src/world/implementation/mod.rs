mod found;
mod observed;
mod raised;

use found::found;
use raised::raised;
use std::collections::{BTreeMap, BTreeSet};
use twa_php::bind::Bind;
use twa_php::index::Index;

const NOT_FOUND: &str = "the tool finds no implementation in the project";
const DIFFERENT: &str = "only one of its implementations throws it";

#[derive(Clone, Debug, Default, PartialEq)]
pub enum Final {
    Thrown,
    #[default]
    Never,
    Unknown(String),
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Thrown {
    pub is_final: Final,
    pub types: BTreeSet<String>,
}

pub struct Implementations<'i> {
    index: &'i Index,
    bind: Bind<'i>,
    known: BTreeMap<String, Thrown>,
}

impl<'i> Implementations<'i> {
    pub fn new(index: &'i Index) -> Self {
        Self { index, bind: Bind::new(index, &crate::library::Library), known: BTreeMap::new() }
    }

    pub fn thrown(&mut self, activity: &str) -> Thrown {
        let (index, bind) = (self.index, &self.bind);
        let thrown = || {
            let all = found(index, activity).into_iter().map(|(class, method)| raised(bind, &class, &method));

            all.reduce(joined).unwrap_or_else(|| Thrown { is_final: Final::Unknown(NOT_FOUND.into()), ..Thrown::default() })
        };

        self.known.entry(activity.into()).or_insert_with(thrown).clone()
    }
}

fn joined(one: Thrown, other: Thrown) -> Thrown {
    let is_final = match (one.is_final, other.is_final) {
        (one, other) if one == other => one,
        (Final::Unknown(reason), _) | (_, Final::Unknown(reason)) => Final::Unknown(reason),
        _ => Final::Unknown(DIFFERENT.into()),
    };

    Thrown { is_final, types: one.types.intersection(&other.types).cloned().collect() }
}
