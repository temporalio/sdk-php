use super::row::{Row, row};

pub const ROWS: &[Row] = &[
    row("PDO::* PDOStatement::* Pdo\\Mysql::* Pdo\\Pgsql::* Pdo\\Sqlite::*"),
    row("mysqli_* mysqli::* mysqli_result::* mysqli_stmt::* mysqli_warning::*"),
    row("pg_*").except("pg_escape_bytea pg_escape_string pg_unescape_bytea"),
    row("SQLite3::*").except("SQLite3::escapeString SQLite3::version"),
    row("SQLite3Result::* SQLite3Stmt::* sqlsrv_*"),
    row("Redis::* RedisArray::* RedisCluster::* RedisSentinel::* Memcached::*"),
    row("MongoDB\\Driver\\Manager::* MongoDB\\Driver\\Server::* MongoDB\\Driver\\Cursor::*"),
    row("MongoDB\\Driver\\Session::* MongoDB\\Driver\\ClientEncryption::*"),
    row("Aerospike::* LevelDB::* LevelDBIterator::* LevelDBSnapshot::*"),
    row("dba_*").except("dba_handlers dba_key_split"),
    row("Swoole\\Coroutine\\MySQL::* Swoole\\Coroutine\\MySQL\\Statement::*"),
    row("Swoole\\Coroutine\\Redis::*"),
];
