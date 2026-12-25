use super::super::class::{CLOCK, ENVIRONMENT, INPUT, OUTPUT, PURE, SHARED_STATE};
use super::super::group::{Group, Rows};

pub const GROUP: Group = Group {
    extensions: &["blackfire", "meminfo", "newrelic", "pcov", "phpdbg", "upload-progress", "xdebug", "xhprof", "zend-debugger"],
    functions: Rows {
        other: Some(OUTPUT),
        rows: &[
            (CLOCK, &["xdebug_time_index"]),
            (INPUT, &["phpdbg_exec", "uploadprogress_get_contents", "uploadprogress_get_info"]),
            (
                ENVIRONMENT,
                &[
                    "blackfireprobe::getmaininstance",
                    "blackfireprobe::getresponseline",
                    "blackfireprobe::isenabled",
                    "blackfireprobe::isverified",
                    "config_get_hash",
                    "debugger_connector_pid",
                    "debugger_get_server_start_time",
                    "get_call_stack",
                    "newrelic\\distributedtracepayload::*",
                    "newrelic_create_distributed_trace_payload",
                    "newrelic_get_browser_timing_footer",
                    "newrelic_get_browser_timing_header",
                    "newrelic_get_linking_metadata",
                    "newrelic_get_trace_metadata",
                    "newrelic_is_sampled",
                    "pcov\\memory",
                    "pcov\\waiting",
                    "phpdbg_get_executable",
                    "xdebug_call_*",
                    "xdebug_code_coverage_started",
                    "xdebug_get_*",
                    "xdebug_is_*",
                    "xdebug_memory_usage",
                    "xdebug_peak_memory_usage",
                ],
            ),
            (
                SHARED_STATE,
                &[
                    "pcov\\clear",
                    "pcov\\collect",
                    "pcov\\start",
                    "pcov\\stop",
                    "xdebug_clear_aggr_profiling_data",
                    "xdebug_disable",
                    "xdebug_enable",
                    "xdebug_set_filter",
                    "xdebug_start_*",
                    "xdebug_stop_*",
                    "xhprof_*",
                ],
            ),
        ],
    },
    constants: Rows { other: Some(PURE), rows: &[(ENVIRONMENT, &["pcov\\version"])] },
};
