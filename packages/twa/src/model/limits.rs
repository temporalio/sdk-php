use super::{MEMORY_LIMIT, Model, NO_CHECKER, NO_PROGRESS, TIME_LIMIT};
use crate::children::spent;
use crate::model::merged;
use crate::open::Open;
use serde_json::Value;
use std::sync::PoisonError;
use std::thread;
use std::time::Duration;

const NO_PROGRESS_LIMIT: &str =
    "wall time limit, because the model checker used almost no processor time. Stop other programs on this computer, then run the command again.";
const TOOL_MEMORY: u64 = 64;
const CHECKER_RESERVE: u64 = 128;
const THREAD_MEMORY: u64 = 256;
const MAX_THREADS: usize = 8;
const CHECKER_MINIMUM: u64 = 2;
pub(crate) const STOPPED: &str = "The check stopped at the ";

impl Model {
    pub(crate) fn limit_message(&self, report: &Value, sampled: Option<(u64, usize)>) -> String {
        if report["status"] == NO_PROGRESS {
            return format!("{STOPPED}{NO_PROGRESS_LIMIT}");
        }
        if report["status"] == NO_CHECKER {
            return format!(
                "{STOPPED}memory limit of {} MB before the model checker started. Give a memory limit of at least {} MB.",
                self.memory,
                self.smallest_memory()
            );
        }
        let stop = match report["status"].as_str() {
            Some(TIME_LIMIT) => format!("time limit of {} seconds", self.seconds.unwrap_or_default()),
            Some(merged::OPEN) => format!("depth limit of {} workflow tasks", merged::LARGEST_DEPTH),
            _ => format!("memory limit of {} MB", self.memory),
        };
        let sampled = sampled.map_or_else(String::new, |(runs, depth)| format!(" {runs} sampled runs to the depth {depth} found no violation."));

        limit_text(&stop, &sampled)
    }

    fn smallest_memory(&self) -> u64 {
        (TOOL_MEMORY + u64::from(self.parallel_checks.max(1)) * (CHECKER_RESERVE + CHECKER_MINIMUM)).next_power_of_two()
    }

    pub(super) fn share(&self) -> u64 {
        u64::from(self.memory).saturating_sub(TOOL_MEMORY) / u64::from(self.parallel_checks.max(1))
    }

    pub(super) fn checker_memory(&self) -> Option<u64> {
        Some(self.share().saturating_sub(CHECKER_RESERVE)).filter(|memory| *memory >= CHECKER_MINIMUM)
    }

    pub(super) fn budget(&self) -> Option<Duration> {
        let deadline = *self.deadline.lock().unwrap_or_else(PoisonError::into_inner);

        deadline.map(|deadline| deadline.saturating_sub(spent()))
    }
}

pub(crate) fn limit_text(stop: &str, sampled: &str) -> String {
    format!("{STOPPED}{stop}.{sampled} Give the option maxOperations or a smaller world.")
}

pub(super) fn open_after(report: &Value) -> Open {
    if report["status"] == NO_PROGRESS { Open::NoProgress } else { Open::Limit }
}

pub(crate) fn is_limit(report: &Value) -> bool {
    [MEMORY_LIMIT, TIME_LIMIT, NO_CHECKER, NO_PROGRESS, merged::OPEN].iter().any(|status| report["status"] == *status)
}

pub(crate) fn units(memory: u32, jobs: usize) -> usize {
    let free = u64::from(memory).saturating_sub(TOOL_MEMORY);
    let fitting = usize::try_from(free / THREAD_MEMORY).unwrap_or(usize::MAX);

    MAX_THREADS.min(jobs).min(fitting).max(1)
}

pub(crate) fn cores() -> usize {
    thread::available_parallelism().map_or(1, |count| count.get())
}
