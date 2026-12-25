use crate::library::Shelf;
use interpreter::Report;
use interpreter::bound::graph::Graph;
use interpreter::sound::{Proof, Violation};
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::sync::{LazyLock, Mutex};
use std::thread::Builder;
use std::time::Duration;
use twa_php::index::Index;

const STACK: usize = 256 << 20;
static TIME: LazyLock<Duration> = LazyLock::new(|| Duration::from_secs(std::env::var("TWA_TIME").map_or(20, |time| time.parse().unwrap())));
const MANIFEST: &str = r#"{"autoload": {"classmap": ["src"]}}"#;
const PATH: &str = "src/all.php";

static COUNT: AtomicUsize = AtomicUsize::new(0);

pub enum End {
    Proved(Box<Proof>, Option<String>),
    Time,
    Panic,
}

fn folder_of(code: &[u8]) -> PathBuf {
    let folder = std::env::temp_dir().join(format!("twa-sound-{}-{}", std::process::id(), COUNT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir_all(folder.join("src")).unwrap();
    std::fs::write(folder.join("composer.json"), MANIFEST).unwrap();
    std::fs::write(folder.join(PATH), code).unwrap();

    folder
}

fn index_of(folder: &Path) -> Index {
    let before: String = (1..interpreter::bound::first()).map(|number| format!("function before_{number}() {}\n", "{}")).collect();
    std::fs::write(folder.join("before.php"), format!("<?php\n{before}")).unwrap();
    let index = Index::open(folder, vec![]).unwrap_or_else(|error| panic!("{error}"));
    assert!(index.file("before.php").is_ok());

    index
}

pub fn facts(code: &[u8]) -> String {
    let folder = folder_of(code);
    let index = index_of(&folder);
    let text = interpreter::sound::text(&index, PATH);
    std::fs::remove_dir_all(folder).ok();

    text
}

pub fn prove(code: &[u8], outside: Vec<u8>) -> End {
    turns(code, vec![outside]).remove(0)
}

pub fn turns(code: &[u8], turns: Vec<Vec<u8>>) -> Vec<End> {
    let folder = folder_of(code);
    let (sender, receiver) = channel();
    let count = turns.len();
    let (code, own) = (code.to_vec(), folder.clone());
    let work = move || {
        let index = index_of(&own);
        let graph = Graph::of(&index, PATH).map(Rc::new);
        for outside in turns {
            let (report, mut proof) = interpreter::bound::prove(&code, PATH, &Shelf::new(), graph.clone(), outside.clone());
            if proof.is_analysed && proof.violation.is_none() {
                proof.violation = other_output(&report, &interpreter::bound::prove(&code, PATH, &Shelf::new(), None, outside).0);
            }
            let unknown = report.unknown.map(|unknown| format!("{}:{}: {}", unknown.line, unknown.kind, unknown.reason));
            sender.send((proof, unknown)).ok();
        }
    };
    Builder::new().stack_size(STACK).spawn(work).unwrap();
    let mut ends = vec![];
    for _ in 0..count {
        match receiver.recv_timeout(*TIME) {
            Ok((proof, unknown)) => ends.push(End::Proved(Box::new(proof), unknown)),
            Err(error) => {
                ends.push(if error == RecvTimeoutError::Timeout { End::Time } else { End::Panic });
                break;
            }
        }
    }
    std::fs::remove_dir_all(folder).ok();

    ends
}

fn other_output(bound: &Report, late: &Report) -> Option<Violation> {
    if bound.unknown.is_some() || late.unknown.is_some() {
        return None;
    }
    let (bound, late) = (without_numbers(&bound.printed), without_numbers(&late.printed));
    let same = bound.chars().zip(late.chars()).take_while(|(bound, late)| bound == late).count();
    let rest = |text: &str| text.chars().skip(same).take(60).collect::<String>();
    let detail = format!("the graph prints {:?}, and the program prints {:?}", rest(&bound), rest(&late));

    (bound != late).then(|| Violation { claim: "the output", line: 0, place: format!("character {same}"), detail })
}

fn without_numbers(printed: &[u8]) -> String {
    let text = String::from_utf8_lossy(printed);
    let mut parts = text.split_inclusive(['#', '$']);
    let first = parts.next().unwrap_or_default();

    parts.fold(first.into(), |text, part| text + part.trim_start_matches(|letter: char| letter.is_ascii_hexdigit()))
}

pub fn line(name: &str, end: &End) -> String {
    match end {
        End::Time => format!("time\t{name}"),
        End::Panic => format!("panic\t{name}"),
        End::Proved(proof, unknown) => {
            let counts = &proof.counts;
            let numbers = format!("{}\t{}\t{}\t{}", proof.steps, counts.known, counts.typed, counts.nothing);
            let unknown = unknown.as_deref().unwrap_or_default();
            match &proof.violation {
                Some(wrong) => format!(
                    "violation\t{name}\t{numbers}\t{unknown}\t{}\t{}\t{}\t{}",
                    wrong.claim,
                    wrong.line,
                    wrong.place,
                    wrong.detail.replace(['\n', '\t'], " ")
                ),
                None => format!("{}\t{name}\t{numbers}\t{unknown}", if proof.is_analysed { "sound" } else { "refused" }),
            }
        }
    }
}

pub fn each(programs: &[(String, Vec<u8>)], prove: &(dyn Fn(&[u8]) -> End + Sync)) -> Vec<(String, End)> {
    let next = AtomicUsize::new(0);
    let ends = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                while let Some((name, code)) = programs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let end = prove(code);
                    ends.lock().unwrap().push((name.clone(), end));
                }
            });
        }
    });

    ends.into_inner().unwrap()
}

pub fn all(programs: &[(String, Vec<u8>)], results: &Path) {
    let ends = each(programs, &|code| prove(code, vec![]));
    let mut lines: Vec<_> = ends.iter().map(|(name, end)| line(name, end) + "\n").collect();
    lines.sort();
    std::fs::write(results, lines.concat()).unwrap();
}

#[cfg(test)]
mod tests {
    use super::{PATH, folder_of, other_output};
    use crate::library::Shelf;
    use interpreter::Report;
    use interpreter::bound::graph::Graph;
    use interpreter::sound::Violation;
    use std::rc::Rc;
    use twa_ir::effect::{Outcome, Throws};
    use twa_ir::graph::Constant;
    use twa_ir::value::{Content, Value};
    use twa_php::index::Index;

    const CALL: &str = "<?php class A { public $n = 1; } function f($a) { $a->n = 2; return 5; } $a = new A; $x = f($a);";
    const RAISE: &str = "<?php function f() { throw new Exception; } try { f(); } catch (Exception $e) { echo 1; }";
    const ROW: &str = "<?php $x = strlen('abc' . 'd');";

    fn report(printed: &str) -> Report {
        Report { printed: printed.into(), unknown: None }
    }

    #[test]
    fn a_graph_that_prints_a_different_number_is_wrong() {
        assert_eq!(other_output(&report("1"), &report("2")).map(|wrong| wrong.detail).as_deref(), Some("the graph prints \"1\", and the program prints \"2\""));
    }

    #[test]
    fn a_graph_that_prints_a_different_number_of_an_object_is_not_wrong() {
        assert!(other_output(&report("object(C)#1 (0)"), &report("object(C)#2 (0)")).is_none());
    }

    fn wrong(code: &str, change: impl Fn(&mut Graph)) -> Option<Violation> {
        let folder = folder_of(code.as_bytes());
        let index = Index::open(&folder, vec![]).unwrap();
        let mut graph = Graph::of(&index, PATH).unwrap();
        change(&mut graph);
        let proof = interpreter::bound::prove(code.as_bytes(), PATH, &Shelf::new(), Some(Rc::new(graph)), vec![]).1;
        std::fs::remove_dir_all(folder).unwrap();

        proof.violation
    }

    fn claim(code: &str, change: impl Fn(&mut Graph)) -> &'static str {
        wrong(code, change).unwrap().claim
    }

    fn seven() -> Value {
        Value::constant(Constant::Int(7))
    }

    #[test]
    fn true_facts_have_no_violation() {
        assert!(wrong(CALL, |_| {}).is_none());
    }

    #[test]
    fn true_exceptions_have_no_violation() {
        assert!(wrong(RAISE, |_| {}).is_none());
    }

    #[test]
    fn a_false_value_of_a_slot_is_found() {
        let change = |graph: &mut Graph| graph.facts.seen.values_mut().flat_map(|seen| &mut seen.looked).for_each(|value| *value = seven());

        assert_eq!(claim(CALL, change), "a slot");
    }

    #[test]
    fn a_step_that_is_not_reached_is_found() {
        assert_eq!(claim(CALL, |graph| graph.facts.seen.clear()), "a reached step");
    }

    #[test]
    fn an_absent_target_is_found() {
        assert_eq!(claim(CALL, |graph| graph.calls.values_mut().for_each(|contexts| contexts.clear())), "a target of a call");
    }

    #[test]
    fn a_false_result_is_found() {
        let change = |graph: &mut Graph| graph.facts.exits.iter_mut().for_each(|exits| exits.returned = Some(seven()));

        assert_eq!(claim(CALL, change), "a result");
    }

    #[test]
    fn an_absent_write_is_found() {
        let change = |graph: &mut Graph| graph.facts.exits.iter_mut().for_each(|exits| exits.places.clear());

        assert_eq!(claim(CALL, change), "the writes of a call");
    }

    fn without_writes(code: &str) -> Option<String> {
        wrong(code, |graph| graph.facts.exits.iter_mut().for_each(|exits| exits.places.clear())).map(|violation| violation.detail)
    }

    #[test]
    fn an_absent_write_into_a_variable_is_found() {
        let code = "<?php function f(&$x) { $x = 2; return 5; } $a = 1; f($a);";

        assert_eq!(without_writes(code).unwrap(), "the call changes the variable $a, and the engine does not know it");
    }

    #[test]
    fn an_absent_write_into_a_field_with_a_reference_is_found() {
        let code = "<?php class A { public $n = 1; } function f(&$x) { $x = 2; return 5; } $a = new A; f($a->n);";

        assert_eq!(without_writes(code).unwrap(), "the call changes Text([110]) of A#1, and the engine does not know it");
    }

    #[test]
    fn a_true_write_into_a_field_with_a_reference_has_no_violation() {
        let code = "<?php class A { public $n = 1; } function f(&$x) { $x = 2; return 5; } $a = new A; f($a->n);";

        assert!(wrong(code, |_| {}).is_none());
    }

    #[test]
    fn an_absent_exception_is_found() {
        assert_eq!(claim(RAISE, |graph| graph.facts.raises.clear()), "an exception");
    }

    #[test]
    fn a_false_exception_is_found() {
        let change = |graph: &mut Graph| graph.facts.exits.iter_mut().for_each(|exits| exits.raised = Some(seven()));

        assert_eq!(claim(RAISE, change), "an exception that leaves");
    }

    #[test]
    fn a_false_result_of_a_row_is_found() {
        let change =
            |graph: &mut Graph| graph.facts.effects.values_mut().for_each(|effect| effect.result = Outcome::Value(Content::constant(Constant::Int(7))));

        assert_eq!(claim(ROW, change), "the result of a row");
    }

    #[test]
    fn a_false_exception_of_a_row_is_found() {
        let code = "<?php try { $x = 1 % 0; } catch (Error $e) { echo 1; }";
        let change = |graph: &mut Graph| graph.facts.effects.values_mut().for_each(|effect| effect.throws = Throws::Nothing);

        assert_eq!(claim(code, change), "the exceptions of a row");
    }
}
