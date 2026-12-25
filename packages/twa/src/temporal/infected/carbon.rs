use super::Kind;
use super::row::{Row, row};
use crate::php::CleanWith::{AbsoluteText, Argument, CompleteFormat, Date, NotKnown};

pub const CARBON: &str = "vendor/nesbot/carbon/";

const NAMESPACE: &str = "Carbon\\";
const TRAITS: &str = "Traits\\";
const MACRO: &str = "the class does not have the method, it can be a macro";
const FILTER: &str = "the function reads the clock when it gets no date";
const ISO_FORMAT: &str = "the format of the date is not known";

const MACROS: Row = row("__call __callStatic").clean_with(NotKnown(MACRO));

const FUNCTIONS_OF_DATES: &[Row] = &[
    row("now nowAs nowAsCarbon nowWithSameTz today tomorrow yesterday"),
    row("isToday isTomorrow isYesterday isPast isFuture isNowOrPast isNowOrFuture"),
    row("isCurrent* isNext* isLast*").except("isLastOfMonth"),
    row("ago fromNow toNow createFromDate createFromTime"),
    row("createMidnightDate").clean_with(Argument(2)),
    row("createSafe").clean_with(Argument(5)),
    row("diff diffAsCarbonInterval diffAsDateInterval diffAsDuration").clean_with(Date(0)),
    row("diffIn* floatDiffIn*")
        .except("diffInUnit diffInDaysFiltered diffInHoursFiltered")
        .clean_with(Date(0)),
    row("diffInUnit").clean_with(Date(1)),
    row("diffFiltered diffInDaysFiltered diffInHoursFiltered").clean_with(NotKnown(FILTER)),
    row("diffForHumans *DiffForHumans from since to until timespan calendar").clean_with(Date(0)),
    row("average min minimum max maximum carbonize isBirthday").clean_with(Date(0)),
    row("setDateFrom setTimeFrom setDateTimeFrom").clean_with(Date(0)),
    row("isSame*")
        .except("isSameUnit isSameAs")
        .clean_with(Date(0)),
    row("isSameUnit isSameAs").clean_with(Date(1)),
    row("eq equalTo ne notEqualTo gt greaterThan isAfter lt lessThan isBefore").clean_with(Date(0)),
    row("gte greaterThanOrEqualTo lte lessThanOrEqualTo").clean_with(Date(0)),
    row("make parse rawParse parseFromLocale createFromTimeString").clean_with(AbsoluteText),
    row("createFromFormat createFromLocaleFormat rawCreateFromFormat").clean_with(CompleteFormat),
    row("createFromIsoFormat createFromLocaleIsoFormat").clean_with(NotKnown(ISO_FORMAT)),
    MACROS,
];
const NEW_DATES: &[Row] = &[row("__construct").clean_with(AbsoluteText)];
const WAITS: &[Row] = &[row("sleep")];
const INTERVALS: &[Row] = &[
    row("compare compareDateIntervals stepBy"),
    row("diff").clean_with(Argument(1)),
    row("toPeriod").clean_with(Date(0)),
    MACROS,
];
const PERIODS: &[Row] = &[
    row("isStarted isEnded isInProgress sinceNow untilNow"),
    row("__construct create createFromArray make start since").clean_with(Date(0)),
    row("startsAt startsBefore startsBeforeOrAt startsAfter startsAfterOrAt").clean_with(Date(0)),
    row("endsAt endsBefore endsBeforeOrAt endsAfter endsAfterOrAt contains").clean_with(Date(0)),
    row("monthly quarterly yearly").clean_with(Date(0)),
    MACROS,
];
const TIME_ZONES: &[Row] =
    &[row("toOffsetName toOffsetTimeZone toRegionName toRegionTimeZone").clean_with(Argument(0))];
const UNITS: &[Row] = &[row("stepBy"), row("toPeriod").clean_with(Date(0))];
const MONTHS: &[Row] = &[
    row("ofTheYear").clean_with(Argument(0)),
    row("locale").clean_with(Argument(1)),
];
const WEEK_DAYS: &[Row] = &[
    row("next").clean_with(Argument(0)),
    row("locale").clean_with(Argument(1)),
];

type Table = &'static [(Kind, &'static [Row])];

const FACTORIES: Table = &[(Kind::Time, FUNCTIONS_OF_DATES), (Kind::Wait, WAITS)];
const DATES: Table = &[
    (Kind::Time, FUNCTIONS_OF_DATES),
    (Kind::Time, NEW_DATES),
    (Kind::Wait, WAITS),
];

fn table(class: &str) -> Table {
    match class {
        "CarbonInterval" => &[(Kind::Time, INTERVALS)],
        "CarbonPeriod" | "CarbonPeriodImmutable" => &[(Kind::Time, PERIODS)],
        "CarbonTimeZone" => &[(Kind::Time, TIME_ZONES)],
        "Unit" => &[(Kind::Time, UNITS)],
        "Month" => &[(Kind::Time, MONTHS)],
        "WeekDay" => &[(Kind::Time, WEEK_DAYS)],
        "Factory" | "FactoryImmutable" | "WrapperClock" => FACTORIES,
        "Carbon" | "CarbonImmutable" | "CarbonInterface" => DATES,
        class if class.starts_with(TRAITS) => DATES,
        _ => &[],
    }
}

pub fn infection_of_carbon(function: &str) -> Option<(Kind, &'static Row)> {
    let (class, method) = function.strip_prefix(NAMESPACE)?.split_once("::")?;
    let table = table(class).iter();
    let mut rows = table.flat_map(|(kind, rows)| rows.iter().map(|row| (*kind, row)));
    rows.find(|(_, row)| row.has(method))
}
