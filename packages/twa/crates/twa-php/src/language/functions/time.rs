use super::super::types::Types;
use super::fact::{Fact, Gives, row};
use super::when::When::{Always, Below, Both, Missing, RelativeDate};
use twa_ir::effect::Read::{Clock, Environment, Pause, Random, SharedState, TimeZone};

pub const ROWS: &[Fact] = &[
    row("checkdate"),
    row("date").reads(&[(Missing(1), Clock), (Always, TimeZone)]),
    row("date_default_timezone_get").reads(&[(Always, Environment)]),
    row("date_default_timezone_set").reads(&[(Always, SharedState)]),
    row("getdate").gives(Gives::ArrayOf(Types::KEY)).reads(&[(Missing(0), Clock), (Always, TimeZone)]),
    row("gmdate").reads(&[(Missing(1), Clock)]),
    row("gmmktime").reads(&[(Missing(1), Clock), (Missing(2), Clock), (Missing(3), Clock), (Missing(4), Clock), (Missing(5), Clock)]),
    row("hrtime").gives(Gives::Types(Types::PLAIN)).reads(&[(Always, Clock)]),
    row("idate").raises(&[(Always, "ValueError")]).reads(&[(Missing(1), Clock), (Always, TimeZone)]),
    row("localtime").gives(Gives::ArrayOf(Types::INT)).reads(&[(Missing(0), Clock), (Always, TimeZone)]),
    row("microtime").reads(&[(Always, Clock)]),
    row("mktime").reads(&[(Missing(1), Clock), (Missing(2), Clock), (Missing(3), Clock), (Missing(4), Clock), (Missing(5), Clock), (Always, TimeZone)]),
    row("sleep").raises(&[(Below(0, 0), "ValueError")]).reads(&[(Always, Pause)]),
    row("strtotime").reads(&[(Both(&RelativeDate(0), &Missing(1)), Clock), (Always, TimeZone)]),
    row("time").reads(&[(Always, Clock)]),
    row("time_nanosleep").can_raise_anything().reads(&[(Always, Pause)]),
    row("uniqid").reads(&[(Always, Random)]),
    row("usleep").raises(&[(Below(0, 0), "ValueError")]).reads(&[(Always, Pause)]),
];
