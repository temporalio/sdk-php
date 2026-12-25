use super::{Place, findings, found, found_in, placed, system_findings};

#[test]
fn wall_clock() {
    let workflow = "WallClockWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "time()", "wall clock", [18, 19, 310, 315]),
            found(workflow, "mktime()", "wall clock", [18, 28, 319, 325]),
            found(workflow, "new DateTimeImmutable()", "wall clock", [19, 19, 365, 389]),
            found(workflow, "new DateTime()", "wall clock", [19, 45, 391, 411]),
            found(workflow, "Carbon\\CarbonImmutable::now()", "wall clock", [20, 16, 468, 490]),
        ]
    );
    assert_eq!(system_findings("wall clock"), vec![found("SystemWorkflow", "gettimeofday()", "wall clock", [16, 9, 246, 258])]);
}

#[test]
fn finding_two_calls_deep() {
    let workflow = "DeepCallWorkflow";

    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/Tax.php".into(),
            ..found_in(workflow, "date()", "wall clock", [11, 16, 132, 136], &["App\\Lint\\Pricing::total", "App\\Lint\\Tax::rate"])
        }]
    );
}

#[test]
fn trait_method() {
    let workflow = "TraitWorkflow";

    assert_eq!(
        findings(workflow),
        vec![Place {
            file: "workflows/Lint/Clock.php".into(),
            ..found_in(workflow, "hrtime()", "wall clock", [11, 16, 123, 129], &["App\\Lint\\Clock::stamp"])
        }]
    );
}

#[test]
fn explicit_timestamp() {
    let workflow = "TimestampWorkflow";

    assert_eq!(findings(workflow), vec![found(workflow, "gmmktime()", "wall clock", [19, 13, 469, 477])]);
}

#[test]
fn date_constructor() {
    let workflow = "NamedDateWorkflow";

    assert_eq!(
        findings(workflow),
        vec![found(workflow, "new datetime()", "wall clock", [17, 13, 270, 285]), found(workflow, "new DateTimeImmutable()", "wall clock", [18, 13, 299, 338])]
    );
}

#[test]
fn date_format() {
    let workflow = "DateFormatWorkflow";

    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "DateTime::createFromFormat()", "wall clock", [17, 13, 271, 311]),
            found(workflow, "DateTimeImmutable::createFromFormat()", "wall clock", [18, 13, 325, 384]),
            found(workflow, "date_create_from_format()", "wall clock", [19, 13, 398, 421]),
        ]
    );
}

#[test]
fn missing_timestamp() {
    let workflow = "MissingTimestamp";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "date()", "wall clock", [16, 9, 248, 252]),
            found(workflow, "gmdate()", "wall clock", [17, 9, 273, 279]),
            found(workflow, "idate()", "wall clock", [18, 9, 300, 305]),
            found(workflow, "getdate()", "wall clock", [19, 9, 326, 333]),
            found(workflow, "localtime()", "wall clock", [20, 9, 349, 358]),
            found(workflow, "date_create()", "wall clock", [21, 9, 387, 398]),
            found(workflow, "date_create_immutable()", "wall clock", [22, 9, 415, 436])
        ]
    );
}

#[test]
fn relative_date() {
    let workflow = "RelativeDate";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "new DateTime()", "wall clock", [16, 9, 244, 272]),
            found(workflow, "new DateTimeImmutable()", "wall clock", [17, 9, 282, 314]),
            found(workflow, "new DateTime()", "wall clock", [18, 9, 324, 346])
        ]
    );
}

#[test]
fn partial_format() {
    let workflow = "PartialFormat";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "DateTime::createFromFormat()", "wall clock", [18, 9, 277, 324]),
            found(workflow, "date_create_immutable_from_format()", "wall clock", [19, 9, 334, 367])
        ]
    );
}

#[test]
fn complete_format() {
    let workflow = "CompleteFormat";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn unpacked_timestamp() {
    let workflow = "UnpackedTimestamp";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn unknown_date() {
    let workflow = "UnknownDate";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "new DateTimeImmutable()", "wall clock", [16, 9, 256, 303]),
            found(workflow, "date_create()", "possible wall clock", [18, 9, 350, 361])
        ]
    );
}

#[test]
fn date_that_depends_on_the_current_time() {
    let places = findings("CurrentDateWorkflow").into_iter().map(|finding| (finding.construct, finding.reason, finding.line)).collect::<Vec<_>>();
    let clock = |construct: &str, line: u32| (construct.to_string(), "wall clock".into(), line);

    assert_eq!(
        places,
        [
            clock("new DateTimeImmutable()", 20),
            clock("new DateTimeImmutable()", 21),
            clock("new DateTimeImmutable()", 22),
            clock("new DateTimeImmutable()", 23),
            clock("new DateTime()", 24),
            clock("new DateTime()", 25),
            clock("date_create()", 26),
            clock("date_create_immutable()", 27),
            clock("strtotime()", 28),
            clock("Carbon\\Carbon::parse()", 29),
            clock("new Carbon\\Carbon()", 30),
        ]
    );
}

#[test]
fn clock_sources() {
    let workflow = "ClockSources";
    assert_eq!(
        findings(workflow),
        vec![
            found(workflow, "IntlCalendar::getNow()", "wall clock", [16, 9, 244, 267]),
            found(workflow, "new Carbon\\Carbon()", "wall clock", [17, 9, 277, 297]),
            found(workflow, "Carbon\\CarbonImmutable::parse()", "wall clock", [18, 9, 307, 349]),
            found(workflow, "strtotime()", "wall clock", [19, 9, 359, 368]),
            found(workflow, "intlcal_get_now()", "wall clock", [20, 9, 393, 408])
        ]
    );
}

#[test]
fn fixed_strtotime() {
    let workflow = "FixedStrtotime";
    assert_eq!(findings(workflow), vec![]);
}

#[test]
fn forward_date() {
    let workflow = "ForwardDate";
    assert_eq!(findings(workflow), vec![found(workflow, "date()", "wall clock", [17, 31, 307, 313])]);
}

#[test]
fn forward_array_date() {
    let workflow = "ForwardArrayDate";
    assert_eq!(findings(workflow), vec![found(workflow, "date()", "wall clock", [17, 37, 326, 332])]);
}

#[test]
fn joined_function() {
    let workflow = "JoinedFunction";
    assert_eq!(findings(workflow), vec![found(workflow, "mktime()", "wall clock", [19, 9, 328, 350])]);
}

#[test]
fn finding_through_a_value_that_is_not_known_is_possible() {
    let placed = placed("UnknownDate");

    assert_eq!(placed.len(), 2);
    assert_eq!(placed[0].finding.unknown, None);
    assert_eq!(placed[1].finding.unknown.as_deref(), Some("an argument that is not known"));
}

#[test]
fn shortest_chain() {
    let workflow = "ShortestWorkflow";

    assert_eq!(findings(workflow), vec![found_in(workflow, "time()", "wall clock", [12, 44, 195, 199], &["App\\Lint\\BaseClock::tick"]),]);
}
