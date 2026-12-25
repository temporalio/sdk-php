use super::kit::with_flow;
use super::{HEAD, lint, messages};

const ZONE: &str = "->setTimezone(new \\DateTimeZone('UTC'))";
const FORMAT: &str = "3: environment DateTimeImmutable::format()";
const DATE: &str = "3: environment date()";

fn choice(name: &str, condition: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run() {{\nif ({condition}) {{ yield Workflow::timer(1); }} }} }}"))
}

#[test]
fn the_wall_clock_of_a_moment_reads_the_zone() {
    assert_eq!(choice("zone-now", "Workflow::now()->format('G') > 8"), [FORMAT]);
    assert_eq!(choice("zone-date", "date('G', 5) > 8"), [DATE]);
}

#[test]
fn a_moment_with_a_constant_zone_is_permitted() {
    assert_eq!(choice("zone-constant", &format!("Workflow::now(){ZONE}->format('G') > 8")), [""; 0]);
}

#[test]
fn a_part_of_a_moment_without_a_zone_is_permitted() {
    assert_eq!(choice("zone-seconds", "Workflow::now()->getTimestamp() > 8"), [""; 0]);
    assert_eq!(choice("zone-minutes", "strtotime('+30 minutes', 5) > 8"), [""; 0]);
}

#[test]
fn a_zone_that_a_mutable_date_gets_later_is_permitted() {
    let body = "$own = \\DateTime::createFromInterface(Workflow::now()); $own->setTimezone(new \\DateTimeZone('UTC')); if ($own->format('G') > 8) { yield Workflow::timer(1); }";

    assert_eq!(lint("zone-mutable", &format!("#[WorkflowMethod] function run() {{\n{body} }} }}")), [""; 0]);
}

#[test]
fn the_text_of_a_local_date_is_the_same_in_each_zone() {
    assert_eq!(choice("zone-local", "(new \\DateTimeImmutable('2024-01-01'))->format('N') > 5"), [""; 0]);
    assert_eq!(choice("zone-local-moment", "(new \\DateTimeImmutable('2024-01-01'))->getTimestamp() > 5"), ["3: environment new DateTimeImmutable()"]);
}

#[test]
fn a_zone_in_a_private_method_and_in_another_class_is_found() {
    let private =
        "#[WorkflowMethod] function run() { if ($this->hour() > 8) { yield Workflow::timer(1); } } private function hour() {\nreturn date('G', 5); } }";
    let class = "#[WorkflowMethod] function run() { if ((new Hours())->now() > 8) { yield Workflow::timer(1); } } } class Hours { function now() {\nreturn date('G', 5); } }";

    assert_eq!(lint("zone-private", private), [DATE]);
    assert_eq!(lint("zone-class", class), [DATE]);
}

#[test]
fn a_zone_in_the_arguments_of_an_activity_is_not_compared() {
    let members = "#[WorkflowMethod] function run() {\nyield Workflow::executeActivity('send', [date('G', 5)]); } }";

    assert_eq!(lint("zone-argument", members), [""; 0]);
}

#[test]
fn the_message_tells_to_give_a_zone() {
    let flow = format!("{HEAD}#[WorkflowMethod] function run() {{ if (date('G', 5) > 8) {{ yield Workflow::timer(1); }} }} }}");

    assert_eq!(
        messages(&with_flow("zone-message", &flow)),
        ["The time zone can be different in another worker process. Give a constant DateTimeZone, or call setTimezone() with it before format()."]
    );
}
