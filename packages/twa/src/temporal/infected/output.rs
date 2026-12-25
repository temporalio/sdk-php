use super::row::{Row, row};
use crate::php::CleanWith::Argument;

pub const ROWS: &[Row] = &[
    row("echo print"),
    row("printf vprintf var_dump debug_zval_dump debug_print_backtrace phpinfo phpcredits"),
    row("print_r var_export highlight_string").clean_with(Argument(1)),
    row("error_log syslog openlog closelog"),
    row("flush ob_flush ob_end_flush ob_get_flush ob_implicit_flush"),
    row("header header_register_callback header_remove headers_list headers_sent"),
    row("http_response_code setcookie setrawcookie"),
    row("fastcgi_finish_request frankenphp_* headers_send"),
    row("ReflectionExtension::info com_print_typeinfo SWFMovie::output"),
    row("Parle\\Lexer::dump Parle\\RLexer::dump Parle\\Parser::dump Parle\\RParser::dump"),
    row("Imagick::animateImages Imagick::displayImage Imagick::displayImages"),
    row("MongoDB\\Driver\\Monitoring\\mongoc_log swoole_error_log swoole_error_log_ex"),
    row("BlackfireProbe::* newrelic_* newrelic\\DistributedTracePayload::*"),
    row("monitor_*").except("monitor_license_info"),
    row("xdebug_* config_get_hash xhprof_* debugger_* meminfo_dump"),
    row("zend_send_buffer zend_send_file set_job_failed"),
];
