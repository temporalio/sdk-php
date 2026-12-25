use super::row::{Row, row};

pub const ROWS: &[Row] = &[
    row("sleep usleep time_nanosleep time_sleep_until stream_select"),
    row("Grpc\\Timeval::sleepUntil Io\\Poll\\Context::wait readline*"),
    row("SyncEvent::* SyncMutex::* SyncReaderWriter::* SyncSemaphore::*"),
    row("Swoole\\Lock::* Swoole\\Thread\\Barrier::* Swoole\\Thread\\Lock::*"),
];
