use super::row::{Row, row};

pub const ROWS: &[Row] = &[
    row("exit die backticks"),
    row("exec shell_exec system passthru popen pclose proc_* expect_*"),
    row("pcntl_*").except(
        "pcntl_strerror pcntl_errno pcntl_get_last_error pcntl_wexitstatus pcntl_wifcontinued \
         pcntl_wifexited pcntl_wifsignaled pcntl_wifstopped pcntl_wstopsig pcntl_wtermsig",
    ),
    row("posix_kill posix_set* posix_initgroups sapi_windows_generate_ctrl_event win32_*"),
    row("msg_* sem_* shm_* shmop_* SyncSharedMemory::*"),
    row("parallel\\bootstrap parallel\\run parallel\\Channel::* parallel\\Events::*"),
    row("parallel\\Events\\Input::* parallel\\Future::* parallel\\Runtime::* parallel\\Sync::*"),
    row("Pool::* Thread::* Threaded::* Worker::*"),
    row("FFI::cdef FFI::load FFI::scope"),
    row("com::__construct dotnet::__construct com_event_sink com_get_active_object"),
    row("com_load_typelib com_message_pump java java_require java_reload phpdbg_*"),
    row("go defer Swoole\\Coroutine\\go Swoole\\Coroutine\\run Swoole\\Coroutine::*"),
    row("Swoole\\Coroutine\\Channel::* Swoole\\Coroutine\\Scheduler::*"),
    row("Swoole\\Coroutine\\System::* Swoole\\Event::* Swoole\\Process::*"),
    row("Swoole\\Process\\Pool::* Swoole\\Runtime::* Swoole\\Thread::* Swoole\\Timer::*"),
    row("swoole_*").except(
        "swoole_error_log swoole_error_log_ex swoole_hashcode swoole_strerror \
         swoole_substr_json_decode swoole_substr_unserialize swoole_get_mime_type \
         swoole_mime_type_exists swoole_mime_type_get swoole_mime_type_list",
    ),
];
