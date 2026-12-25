mod alternatives;
mod assumed_failures;
mod cases;
mod check;
mod checker;
mod chosen;
mod constants;
mod files;
mod host;
mod limits;
mod loops;
pub(crate) mod merged;
mod messages;
mod names;
mod outcome;
mod places;
mod reachable;
mod results;
mod sample;
mod start;
mod steps;
mod tables;
#[cfg(test)]
mod tests;
mod trace;
mod translate;

use crate::api::failures;
use crate::api::limits::Limits;
use crate::assumed_calls::AssumedCalls;
use crate::error::{Error, Result};
use crate::found_names::FoundOperations;
use crate::options::{Arguments, ModelOptions};
use crate::project::Project;
use crate::sites::Definitions;
use crate::types::Types;
use assumed_failures::AssumedFailures;
use check::Check;
use constants::Input;
use indexmap::IndexMap;
use serde_json::Value;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Mutex;
use std::time::Duration;

pub(crate) use alternatives::{default_value, largest_cases, object_alternatives, object_default};
pub use cases::Cases;
#[cfg(feature = "oracle")]
pub(crate) use cases::{narrowed, sort};
pub use check::Classed;
#[cfg(feature = "oracle")]
pub(crate) use checker::MEGABYTE;
pub(crate) use checker::model_message;
#[cfg(feature = "oracle")]
pub(crate) use files::{has_start_values, write_start_values};
#[cfg(feature = "oracle")]
pub(crate) use limits::limit_text;
pub(crate) use limits::{cores, is_limit, units};
pub(crate) use loops::{cut_loops, cut_of};
#[cfg(feature = "oracle")]
pub(crate) use loops::{endless, looped};
#[cfg(feature = "oracle")]
pub(crate) use messages::asked_queries;
pub(crate) use messages::declared_messages;
pub(crate) use names::module_name;
#[cfg(feature = "oracle")]
pub(crate) use names::{name_in_use, owner, rule_of, standard_in_use};
pub use outcome::{LibraryCall, Outcome};
#[cfg(feature = "oracle")]
pub(crate) use places::repeated;
pub(crate) use results::has_value;
pub(crate) use start::{argument_value, workflow_arguments};
pub use steps::Step;
#[cfg(feature = "oracle")]
pub(crate) use steps::located;
pub(crate) use steps::senders;
pub(crate) use tables::{message, variants};
pub(crate) use trace::read_json;
#[cfg(feature = "oracle")]
pub(crate) use trace::sorted;
pub(crate) use translate::{CANCELED_FAILURE, MEMORY};

const HEADER: &str = "CONSTANTS\n    Null = PhpNull\n    Opaque = Opaque\n    Uninitialized = Uninitialized\n";
pub(crate) const BEFORE_THE_BOUND: &str = "BeforeTheBound";
const VIEW: &str = "VIEW StateKey\n";
const SAMPLED_REPORT: &str = "sampled.json";
const MEMORY_LIMIT: &str = "memory-limit";
const NO_CHECKER: &str = "no-checker";
const ENUM_CASES: usize = 4;
const TIME_LIMIT: &str = "time-limit";
const NO_PROGRESS: &str = "no-progress";
type Results = IndexMap<String, Vec<Value>>;
pub(crate) type Positions = IndexMap<String, Vec<String>>;
type Constants = HashMap<Input, Vec<Value>>;

pub struct Model {
    pub name: String,
    pub module: String,
    pub config: String,
    checks: Vec<Check>,
    pub(crate) results: Results,
    pub(crate) unknown: Vec<String>,
    #[cfg(feature = "oracle")]
    pub(crate) externals: std::collections::HashSet<String>,
    pub(crate) arguments: Arguments,
    pub(crate) positions: Positions,
    cleanups: IndexMap<String, String>,
    shown: Vec<String>,
    max_operations: Option<usize>,
    pub(crate) foreign_ids: Vec<(String, u32)>,
    replay_errors: Vec<Error>,
    pub assumptions: Vec<String>,
    pub library_calls: Vec<LibraryCall>,
    pub(crate) cancels: bool,
    pub(crate) handles_cancellation: bool,
    pub(crate) capped: Vec<String>,
    pub(crate) fixed_inputs: Vec<String>,
    pub(crate) chosen: Vec<String>,
    found_operations: FoundOperations,
    pub(crate) assumed_calls: AssumedCalls,
    pub(crate) versioned: bool,
    minimum_versions: bool,
    pub(crate) merged: bool,
    start_values: bool,
    endless: bool,
    pub(crate) chooses: bool,
    pub(crate) game: String,
    pub(crate) questions: failures::Questions,
    pub(crate) limits: IndexMap<String, Vec<Limits>>,
    assumed_failures: Option<AssumedFailures>,
    pub(crate) bounded_loops: Vec<String>,
    pub(crate) definitions: Definitions,
    never_waits: bool,
    max_messages: usize,
    pub(crate) unproven: Vec<String>,
    each_message: Option<usize>,
    memory: u32,
    parallel_checks: u32,
    seconds: Option<u64>,
    without_sampling: bool,
    cache: Option<PathBuf>,
    deadline: Mutex<Option<Duration>>,
    pub(crate) late: bool,
}

impl Model {
    pub(crate) fn build(project: &Project, class: &str, options: &ModelOptions, world: Option<&Results>, name: &str, replay: bool) -> Result<Self> {
        let types = Types::new(project, options);
        types.instance.replace(class.into());
        loop {
            let translated = Self::translate(&types, class, options, world, name, replay);
            if !types.forget() {
                let (mut model, sites, callers) = translated?;
                model.definitions = sites.map(|sites| sites.definitions(&types, &callers)).unwrap_or_default();
                return Ok(model);
            }
        }
    }

    pub fn convert(project: &Project, class: &str, options: &ModelOptions) -> Result<Self> {
        Self::build(project, class, options, None, &module_name(class), false)
    }

    pub(crate) fn operations(&self) -> Results {
        self.results.clone().into_iter().chain(self.unknown.iter().map(|name| (name.clone(), vec![]))).collect()
    }

    pub(crate) fn check_replay(&self) -> Result<()> {
        self.replay_errors.first().map_or(Ok(()), |error| Err(error.clone()))
    }
}
