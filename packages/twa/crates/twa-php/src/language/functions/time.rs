use super::super::types::Types;
use super::fact::{Fact, Gives, row};
use super::when::When::{Always, Below, Both, LocalDate, Missing, RelativeDate, ShowsZone};
use twa_ir::effect::Read::{Clock, Environment, Pause, Random, Setting, SharedState, TimeZone};

pub const ROWS: &[Fact] = &[
    row("checkdate"),
    row("date").reads(&[(Missing(1), Clock), (ShowsZone(0), TimeZone)]),
    row("date_default_timezone_get").reads(&[(Always, Environment)]),
    row("date_default_timezone_set").reads(&[(Always, SharedState)]),
    row("easter_date").raises(&[(Always, "ValueError")]).reads(&[(Missing(0), Clock), (Always, TimeZone)]),
    row("easter_days").raises(&[(Always, "ValueError")]).reads(&[(Missing(0), Clock)]),
    row("getdate").gives(Gives::ArrayOf(Types::KEY)).reads(&[(Missing(0), Clock), (Always, TimeZone)]),
    row("gmdate").reads(&[(Missing(1), Clock)]),
    row("gmmktime").reads(&[(Missing(1), Clock), (Missing(2), Clock), (Missing(3), Clock), (Missing(4), Clock), (Missing(5), Clock)]),
    row("gmstrftime").can_raise_anything().reads(&[(Missing(1), Clock), (Always, Setting)]),
    row("hrtime").gives(Gives::Types(Types::PLAIN)).reads(&[(Always, Clock)]),
    row("idate").raises(&[(Always, "ValueError")]).reads(&[(Missing(1), Clock), (ShowsZone(0), TimeZone)]),
    row("localtime").gives(Gives::ArrayOf(Types::INT)).reads(&[(Missing(0), Clock), (Always, TimeZone)]),
    row("microtime").reads(&[(Always, Clock)]),
    row("mktime").reads(&[(Missing(1), Clock), (Missing(2), Clock), (Missing(3), Clock), (Missing(4), Clock), (Missing(5), Clock), (Always, TimeZone)]),
    row("sleep").raises(&[(Below(0, 0), "ValueError")]).reads(&[(Always, Pause)]),
    row("strftime").can_raise_anything().reads(&[(Missing(1), Clock), (Always, TimeZone), (Always, Setting)]),
    row("strtotime").reads(&[(Both(&RelativeDate(0), &Missing(1)), Clock), (LocalDate(0), TimeZone)]),
    row("time").reads(&[(Always, Clock)]),
    row("time_nanosleep").can_raise_anything().reads(&[(Always, Pause)]),
    row("uniqid").reads(&[(Always, Random)]),
    row("unixtojd").raises(&[(Always, "ValueError")]).reads(&[(Missing(0), Clock)]),
    row("usleep").raises(&[(Below(0, 0), "ValueError")]).reads(&[(Always, Pause)]),
];
