use super::super::types::Types;
use super::fact::{Fact, Gives, row};
use super::when::When::{self, Always};
use twa_ir::effect::Read::{self, Environment, SharedState};

const ENVIRONMENT: &[(When, Read)] = &[(Always, Environment)];

pub const ROWS: &[Fact] = &[
    row("defined"),
    row("error_get_last").gives(Gives::Types(Types::PLAIN)).reads(&[(Always, SharedState)]),
    row("extension_loaded").reads(ENVIRONMENT),
    row("function_exists"),
    row("gc_enabled").reads(ENVIRONMENT),
    row("getcwd").reads(ENVIRONMENT),
    row("getenv").gives(Gives::Types(Types::PLAIN)).reads(ENVIRONMENT),
    row("gethostname").reads(ENVIRONMENT),
    row("getmypid").reads(ENVIRONMENT),
    row("ini_get").reads(ENVIRONMENT),
    row("memory_get_peak_usage").reads(ENVIRONMENT),
    row("memory_get_usage").reads(ENVIRONMENT),
    row("php_sapi_name").reads(ENVIRONMENT),
    row("phpversion").reads(ENVIRONMENT),
    row("sys_get_temp_dir").reads(ENVIRONMENT),
];
