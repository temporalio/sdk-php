use crate::phpt::Test;
use crate::prove::{self, End};
use crate::random;
use crate::result::Outcome;
use crate::table::Row;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::time::Instant;

const FOLDER: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/proof");
const PROGRAMS: &str = "programs.txt";
const LANGUAGE: &str = "language.txt";
const CONFORMITY: &str = "conformity.txt";
const TOO_LONG: &str = "too_long.txt";
const LATE: &str = "time";

pub type Program = (String, Vec<u8>);
type Findings = BTreeMap<String, Option<&'static str>>;

#[derive(Debug, Default, PartialEq, Eq)]
struct Difference {
    new: Vec<String>,
    repaired: Vec<String>,
    late: Vec<String>,
}

pub fn check(tests: Vec<(String, Test)>) -> bool {
    let started = Instant::now();
    let conformity = compare(&read(CONFORMITY), &findings_of_rows(crate::conformity(&tests)));
    println!("{} tests with an expected output\n{}", tests.len(), text(&conformity));
    let chosen = chosen(tests);
    let programs = programs();
    let language = compare(&read(LANGUAGE), &findings_of_tests(&chosen));
    let own = compare(&read(PROGRAMS), &findings_of_programs(&programs));

    println!("{} language tests\n{}", chosen.len(), text(&language));
    println!("{} programs\n{}", programs.len(), text(&own));
    println!("{:.1} s", started.elapsed().as_secs_f64());

    conformity.is_as_expected() && language.is_as_expected() && own.is_as_expected()
}

pub fn remove_repaired(tests: Vec<(String, Test)>) {
    remove(CONFORMITY, &findings_of_rows(crate::conformity(&tests)));
    remove(LANGUAGE, &findings_of_tests(&chosen(tests)));
    remove(PROGRAMS, &findings_of_programs(&programs()));
}

impl Difference {
    fn is_as_expected(&self) -> bool {
        self.new.is_empty() && self.repaired.is_empty()
    }
}

fn read(name: &str) -> String {
    std::fs::read_to_string(Path::new(FOLDER).join(name)).unwrap()
}

fn chosen(tests: Vec<(String, Test)>) -> Vec<Program> {
    let too_long = read(TOO_LONG);
    let is_short = |name: &String| too_long.lines().all(|line| line != name);

    tests.into_iter().filter(|(name, _)| is_short(name)).map(|(name, test)| (name, test.code)).collect()
}

fn findings_of_rows(rows: Vec<Row>) -> Findings {
    let finding = |outcome| match outcome {
        Outcome::Equal => None,
        Outcome::Unknown { begins: true, .. } => Some("unknown"),
        Outcome::Unknown { begins: false, .. } => Some("wrong before the unknown place"),
        Outcome::Wrong { .. } => Some("wrong"),
        Outcome::Limit(_) => Some(LATE),
        Outcome::Panic(_) => Some("panic"),
    };

    rows.into_iter().map(|row| (row.path, finding(row.outcome))).collect()
}

fn programs() -> Vec<Program> {
    let folder = Path::new(FOLDER).join("programs");
    let entries = |folder: PathBuf| std::fs::read_dir(folder).unwrap().map(|entry| entry.unwrap().path());
    let files = entries(folder.clone()).flat_map(entries);

    files.map(|file| (file.strip_prefix(&folder).unwrap().to_string_lossy().into_owned(), std::fs::read(&file).unwrap())).collect()
}

fn findings_of_tests(tests: &[Program]) -> Findings {
    let ends = prove::each(tests, &|code| prove::prove(code, vec![]));

    ends.into_iter().map(|(name, end)| (name, kind(&end))).collect()
}

fn findings_of_programs(programs: &[Program]) -> Findings {
    let ends = prove::each(programs, &random::with_outside);

    ends.into_iter().map(|(name, end)| (name, claim(&end))).collect()
}

fn claim(end: &End) -> Option<&'static str> {
    match end {
        End::Time => Some(LATE),
        End::Panic => Some("panic"),
        End::Proved(proof, _) if !proof.is_analysed => Some("refused"),
        End::Proved(proof, _) => proof.violation.as_ref().map(|violation| violation.claim),
    }
}

fn kind(end: &End) -> Option<&'static str> {
    match end {
        End::Proved(proof, _) if proof.violation.is_some() => Some("violation"),
        _ => claim(end),
    }
}

fn compare(list: &str, findings: &Findings) -> Difference {
    let mut difference = Difference::default();
    let is_listed = |entry: &str| list.lines().any(|line| line == entry);
    for (name, finding) in findings {
        match finding {
            Some(LATE) => difference.late.push(name.clone()),
            Some(finding) if !is_listed(&format!("{name}\t{finding}")) => difference.new.push(format!("{name}\t{finding}")),
            _ => {}
        }
    }
    difference.repaired = list.lines().filter(|line| is_repaired(line, findings)).map(String::from).collect();

    difference
}

fn is_repaired(line: &str, findings: &Findings) -> bool {
    let (name, expected) = line.split_once('\t').unwrap();

    findings.get(name).is_some_and(|finding| *finding != Some(expected) && *finding != Some(LATE))
}

fn remove(name: &str, findings: &Findings) {
    let list = read(name);
    let kept: String = list.lines().filter(|line| !is_repaired(line, findings)).map(|line| format!("{line}\n")).collect();
    println!("{name}: {} of {} lines stay", kept.lines().count(), list.lines().count());
    std::fs::write(Path::new(FOLDER).join(name), kept).unwrap();
}

fn text(difference: &Difference) -> String {
    let lines = |title: &str, names: &[String]| names.iter().map(|name| format!("  {title}: {name}\n")).collect::<String>();

    lines("not in the list", &difference.new) + &lines("repaired, remove it from the list", &difference.repaired) + &lines("too late", &difference.late)
}

#[cfg(test)]
mod tests {
    use super::{Difference, Findings, PROGRAMS, compare, findings_of_programs, findings_of_rows, programs, read};
    use crate::result::Outcome;
    use crate::table::Row;

    fn findings(finding: Option<&'static str>) -> Findings {
        [("a.php".to_string(), finding)].into()
    }

    #[test]
    fn the_programs_have_the_violations_of_the_list() {
        assert_eq!(compare(&read(PROGRAMS), &findings_of_programs(&programs())), Difference::default());
    }

    #[test]
    fn a_wrong_output_before_an_unknown_place_is_not_only_unknown() {
        let outcome = Outcome::Unknown { line: 3, kind: "Yield".into(), reason: "r".into(), begins: false };

        assert_eq!(findings_of_rows(vec![Row { path: "a.php".into(), outcome }]), findings(Some("wrong before the unknown place")));
    }

    #[test]
    fn a_violation_that_the_list_has_is_expected() {
        assert_eq!(compare("a.php\ta slot\n", &findings(Some("a slot"))), Difference::default());
    }

    #[test]
    fn a_violation_that_the_list_does_not_have_is_new() {
        assert_eq!(compare("", &findings(Some("a slot"))).new, ["a.php\ta slot"]);
    }

    #[test]
    fn a_program_of_the_list_without_a_violation_is_repaired() {
        assert_eq!(compare("a.php\ta slot\n", &findings(None)).repaired, ["a.php\ta slot"]);
    }

    #[test]
    fn a_program_that_is_late_is_not_repaired() {
        assert_eq!(compare("a.php\ta slot\n", &findings(Some("time"))), Difference { late: vec!["a.php".into()], ..Difference::default() });
    }
}
