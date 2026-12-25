use super::super::functions::When::{Above, Always, Below, Both, Given, LocalDate, Missing, NoNumber, OddDate, OddFloat, OddZone, RelativeDate};
use super::super::functions::{Gives, When, row};
use super::Library;
use twa_ir::effect::Read::{self, Clock, TimeZone};

const OWNERS: [&str; 3] = ["carbon\\carbon", "carbon\\carbonimmutable", "carbon\\carboninterface"];
const FAMILY: &str = "carbon::";
const UNITS: [&str; 10] = ["microsecond", "millisecond", "second", "minute", "hour", "day", "week", "month", "quarter", "year"];
const NOW: &[(When, Read)] = &[(Always, Clock), (Missing(0), TimeZone)];
const LARGE: i64 = 1 << 40;
const GROUPS: [&str; 2] = ["week", "quarter"];
const PARSED: &[(When, Read)] = &[(RelativeDate(0), Clock), (Both(&LocalDate(0), &Missing(1)), TimeZone)];

const METHODS: &[&str] = &[
    "__construct	-	null	time:null,string:?	timezone:datetimezone,null,string:?",
    "copy	-	static",
    "diffasdateinterval	-	dateinterval	date:datetimeinterface,null:?	absolute:bool:?",
    "diffascarboninterval	-	carbon\\carboninterval	date:datetimeinterface,null:?	absolute:bool:?	skip:array:?",
    "diffinseconds	-	float,int	date:datetimeinterface,null:?	absolute:bool:?",
    "diffinminutes	-	float,int	date:datetimeinterface,null:?	absolute:bool:?",
    "diffinhours	-	float,int	date:datetimeinterface,null:?	absolute:bool:?",
    "diffindays	-	float,int	date:datetimeinterface,null:?	absolute:bool:?",
    "diffinweeks	-	float,int	date:datetimeinterface,null:?	absolute:bool:?",
    "diffinmonths	-	float,int	date:datetimeinterface,null:?	absolute:bool:?",
    "diffinyears	-	float,int	date:datetimeinterface,null:?	absolute:bool:?",
    "endofday	-	static",
    "equalto	-	bool	date:datetimeinterface:",
    "format	-	string	format:string:",
    "gettimestamp	-	int",
    "greaterthan	-	bool	date:datetimeinterface:",
    "greaterthanorequalto	-	bool	date:datetimeinterface:",
    "lessthan	-	bool	date:datetimeinterface:",
    "lessthanorequalto	-	bool	date:datetimeinterface:",
    "settimezone	-	static	timezone:datetimezone,string:",
    "startofday	-	static",
    "toatomstring	-	string",
    "todatestring	-	string",
    "todatetimeimmutable	-	datetimeimmutable",
    "todatetimestring	-	string	unit:string:?",
    "toiso8601string	-	string",
    "torfc3339string	-	string	extended:bool:?",
    "createfromtimestamp	-s	static	timestamp:float,int:	timezone:datetimezone,null,string:?",
    "instance	-s	static	date:datetimeinterface:",
    "now	-s	static	timezone:datetimezone,null,string:?",
    "parse	-s	static	time:datetimeinterface,null,string:	timezone:datetimezone,null,string:?",
    "today	-s	static	timezone:datetimezone,null,string:?",
    "tomorrow	-s	static	timezone:datetimezone,null,string:?",
    "yesterday	-s	static	timezone:datetimezone,null,string:?",
];

pub const LIBRARY: Library = Library {
    classes: &[
        "Carbon\\CarbonInterface	datetimeinterface,jsonserializable,stringable",
        "Carbon\\Carbon	carbon\\carboninterface,datetime,datetimeinterface,jsonserializable,stringable",
        "Carbon\\CarbonImmutable	carbon\\carboninterface,datetimeimmutable,datetimeinterface,jsonserializable,stringable",
    ],
    signatures: &[],
    facts: &[
        row("carbon::__construct").raises(&[(OddDate(0), "Exception"), (OddZone(1), "Exception")]).reads(PARSED),
        row("carbon::add_unit").gives(Gives::ReceiverOrDeclared).raises(&[(NoNumber(0), "Throwable"), (OddFloat(0), "Exception"), (Given(1), "Throwable")]),
        row("carbon::add_group").gives(Gives::ReceiverOrDeclared).raises(&[
            (NoNumber(0), "Throwable"),
            (OddFloat(0), "Exception"),
            (Below(0, -LARGE), "Exception"),
            (Above(0, LARGE), "Exception"),
            (Given(1), "Throwable"),
        ]),
        row("carbon::copy"),
        row("carbon::createfromtimestamp")
            .raises(&[(OddZone(1), "Exception"), (OddFloat(0), "Exception"), (Below(0, -LARGE), "Exception"), (Above(0, LARGE), "Exception")])
            .reads(&[(Missing(1), TimeZone)]),
        row("carbon::diffasdateinterval").reads(&[(Missing(0), Clock)]),
        row("carbon::diffascarboninterval").reads(&[(Missing(0), Clock)]),
        row("carbon::diffin").reads(&[(Missing(0), Clock)]),
        row("carbon::endofday").gives(Gives::ReceiverOrDeclared),
        row("carbon::equalto"),
        row("carbon::format"),
        row("carbon::gettimestamp"),
        row("carbon::greaterthan"),
        row("carbon::greaterthanorequalto"),
        row("carbon::instance"),
        row("carbon::lessthan"),
        row("carbon::lessthanorequalto"),
        row("carbon::now").raises(&[(OddZone(0), "Exception")]).reads(NOW),
        row("carbon::parse").raises(&[(OddDate(0), "Exception"), (OddZone(1), "Exception")]).reads(PARSED),
        row("carbon::settimezone").gives(Gives::ReceiverOrDeclared).raises(&[(OddZone(0), "Exception")]),
        row("carbon::startofday").gives(Gives::ReceiverOrDeclared),
        row("carbon::toatomstring"),
        row("carbon::todatestring"),
        row("carbon::todatetimeimmutable"),
        row("carbon::todatetimestring").raises(&[(Given(0), "Throwable")]),
        row("carbon::toiso8601string"),
        row("carbon::torfc3339string"),
        row("carbon::today").raises(&[(OddZone(0), "Exception")]).reads(NOW),
        row("carbon::tomorrow").raises(&[(OddZone(0), "Exception")]).reads(NOW),
        row("carbon::yesterday").raises(&[(OddZone(0), "Exception")]).reads(NOW),
    ],
};

pub fn signatures() -> impl Iterator<Item = &'static str> {
    OWNERS
        .into_iter()
        .flat_map(|owner| METHODS.iter().map(|line| (*line).to_string()).chain(units()).map(move |line| format!("{owner}::{line}").leak() as &str))
}

fn units() -> impl Iterator<Item = String> {
    let names = ["add", "sub"].into_iter().flat_map(|verb| UNITS.into_iter().flat_map(move |unit| [format!("{verb}{unit}"), format!("{verb}{unit}s")]));

    names.map(|name| format!("{name}\t-\tstatic\tvalue:mixed:?\toverflow:bool,null:?"))
}

pub fn family(name: &str) -> String {
    let Some(method) = OWNERS.iter().find_map(|owner| name.strip_prefix(owner)?.strip_prefix("::")) else { return name.into() };
    let unit = ["add", "sub"].iter().find_map(|verb| method.strip_prefix(verb)).map(|rest| rest.trim_end_matches('s'));
    let kind = match unit {
        Some(unit) if GROUPS.contains(&unit) => "add_group",
        Some(unit) if UNITS.contains(&unit) => "add_unit",
        _ if method.starts_with("diffin") => "diffin",
        _ => method,
    };

    format!("{FAMILY}{kind}")
}
