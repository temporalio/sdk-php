use super::{MEMORY_LIMIT, Model, NO_CHECKER, NO_PROGRESS, TIME_LIMIT};
use crate::children::spent;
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
        let stop = match report["status"] == TIME_LIMIT {
            true => format!("time limit of {} seconds", self.seconds.unwrap_or_default()),
            false => format!("memory limit of {} MB", self.memory),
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

#[cfg(target_os = "macos")]
pub(crate) fn resident() -> u64 {
    let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
    let size = libc::c_int::try_from(std::mem::size_of::<libc::proc_taskinfo>()).unwrap_or(libc::c_int::MAX);
    match unsafe { libc::proc_pidinfo(libc::getpid(), libc::PROC_PIDTASKINFO, 0, (&raw mut info).cast(), size) } == size {
        true => info.pti_resident_size,
        false => 0,
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn resident() -> u64 {
    let pages = std::fs::read_to_string("/proc/self/statm").ok().and_then(|text| text.split_whitespace().nth(1)?.parse::<u64>().ok()).unwrap_or_default();
    pages * u64::try_from(unsafe { libc::sysconf(libc::_SC_PAGESIZE) }).unwrap_or_default()
}

pub(crate) fn limit_text(stop: &str, sampled: &str) -> String {
    format!("{STOPPED}{stop}.{sampled} Give the option maxOperations or a smaller world.")
}

pub(crate) fn is_limit(report: &Value) -> bool {
    [MEMORY_LIMIT, TIME_LIMIT, NO_CHECKER, NO_PROGRESS].iter().any(|status| report["status"] == *status)
}

pub(crate) fn units(memory: u32, jobs: usize) -> usize {
    let free = u64::from(memory).saturating_sub(TOOL_MEMORY);
    let fitting = usize::try_from(free / THREAD_MEMORY).unwrap_or(usize::MAX);

    MAX_THREADS.min(jobs).min(fitting).max(1)
}

pub(crate) fn cores() -> usize {
    thread::available_parallelism().map_or(1, |count| count.get())
}
