use std::collections::BTreeSet;
use twa_lint::{ClassReport, Finding, Mark, NotRead, ProjectReport};

const LEVEL: &str = "  ";
const WITHOUT_EFFECTS: &str = " The findings do not contain an effect of these calls.";

pub fn text(report: &ProjectReport) -> String {
    let classes = report.classes.iter().flat_map(class);

    classes.chain([String::new(), summary(report)]).collect::<Vec<_>>().join("\n")
}

fn class(own: &ClassReport) -> Vec<String> {
    let findings = own.findings.iter().flat_map(|placed| finding(&placed.finding));

    std::iter::once(format!("{:<6} {}", own.mark(), own.class)).chain(findings).chain(own.not_read.iter().map(not_read)).collect()
}

fn finding(own: &Finding) -> Vec<String> {
    let through = own.unknown.as_ref().map(|unknown| format!("  possible: {unknown}")).unwrap_or_default();
    let head = format!("{LEVEL}{}:{}  {}  {}{through}", own.file, own.line, own.code, own.construct);
    let calls = own.chain.iter().chain([&own.construct]).enumerate().map(|(depth, call)| format!("{}{call}", LEVEL.repeat(depth + 2)));

    std::iter::once(head).chain(calls).chain([format!("{}{}", LEVEL.repeat(2), own.message)]).collect()
}

fn not_read(own: &NotRead) -> String {
    let (file, line) = own.places.first().expect("a cause has a place");
    let more = counted(own.places.len() - 1, "more place", "more places");
    let calls = counted(own.calls.values().map(BTreeSet::len).sum(), "call on its result", "calls on its result");

    format!("{LEVEL}{file}:{line}  not read  {}{more}{calls}", own.cause)
}

fn counted(count: usize, one: &str, many: &str) -> String {
    match count {
        0 => String::new(),
        1 => format!(", 1 {one}"),
        count => format!(", {count} {many}"),
    }
}

fn summary(report: &ProjectReport) -> String {
    let marks: Vec<_> = Mark::ALL.map(|mark| format!("{} {mark}", report.classes.iter().filter(|own| own.mark() == mark).count())).into();
    let not_read: usize = report.not_read().iter().map(|own| own.places.len()).sum();
    let note = if not_read == 0 { "" } else { WITHOUT_EFFECTS };

    format!(
        "Classes: {}. Not checked: {}. Findings: {}. Calls that were not read: {not_read}.{note}",
        marks.join(", "),
        report.not_checked.len(),
        report.findings().len(),
    )
}
