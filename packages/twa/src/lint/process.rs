use super::rule::Rule;

pub(super) const PROCESS: &str = "process";

pub(super) const RULE: Rule = Rule {
    reason: PROCESS,
    families: &["pcntl_", "posix_"],
    functions: &["exec", "shell_exec", "system", "passthru", "proc_open", "proc_close", "proc_get_status", "proc_terminate", "proc_nice", "popen", "pclose"],
    ..Rule::NONE
};
