use super::Entry;
use super::call::Call;
use interpreter::host::{Handler, Level, Stop};
use interpreter::value::Value;

pub const FUNCTIONS: &[Entry] = &[
    ("error_reporting(?int $error_level = null)", |call| Ok(Value::Int(call.machine.reporting(call.int(0).map(|level| i64::from(level as i32)))))),
    ("set_error_handler(?callable $callback, int $error_levels = E_ALL)", |call| set_handler(call, Handler::Error)),
    ("set_exception_handler(?callable $callback)", |call| set_handler(call, Handler::Exception)),
    ("trigger_error(string $message, int $error_level = E_USER_NOTICE)", trigger_error),
    ("gc_collect_cycles()", |call| Ok(Value::Int(call.machine.collect_cycles()?))),
];

const ALL: i64 = 30719;
const USER_ERROR: i64 = 256;
const USER_WARNING: i64 = 512;
const USER_NOTICE: i64 = 1024;
const USER_DEPRECATED: i64 = 16384;

fn set_handler(call: &mut Call, handler: Handler) -> Result<Value, Stop> {
    let callback = Some(call.value(0)).filter(|callback| !callback.is_null());

    call.machine.set_handler(handler, callback, call.int(1).unwrap_or(ALL))
}

fn trigger_error(call: &mut Call) -> Result<Value, Stop> {
    let level = call.int(1).unwrap_or(USER_NOTICE);
    if ![USER_ERROR, USER_WARNING, USER_NOTICE, USER_DEPRECATED].contains(&level) {
        return Err(call.value_error(1, "must be one of E_USER_ERROR, E_USER_WARNING, E_USER_NOTICE, or E_USER_DEPRECATED"));
    }
    if level == USER_ERROR {
        let message = "Passing E_USER_ERROR to trigger_error() is deprecated since 8.4, throw an exception or call exit with a string message instead";
        call.machine.notice(Level::Deprecated, message)?;
    }
    let message = String::from_utf8(call.bytes(0).to_vec()).map_err(|_| Stop::Unknown("trigger_error() of a text that is not UTF-8".into()))?;
    call.machine.trigger(level, &message)?;

    Ok(Value::Bool(true))
}
