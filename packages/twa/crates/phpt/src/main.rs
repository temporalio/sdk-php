mod check;
mod library;
mod marks;
mod oracle;
mod phpt;
mod proof;
mod prove;
mod random;
mod result;
mod rule;
mod table;

use phpt::Test;
use proof::Program;
use result::Outcome;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;
use table::Row;

const FOLDERS: [&str; 3] = ["Zend/tests", "tests/lang", "tests/classes"];
const ONLY_BEFORE_8_6: [&str; 1] = ["Zend/tests/readonly_props/readonly_with_default.phpt"];
const USAGE: &str = "phpt <folder of php-src> [file for the result of each test]\nphpt php <folder of php-src> <program php> <number of tests>\nphpt run <file>\nphpt library <program php> <number of calls for each function>\nphpt scripts <program php> <number of scripts for each function>\nphpt proof <folder of php-src>\nphpt proof <folder of php-src> repaired\nphpt prove <folder of php-src> <file for the results>\nphpt prove <file>\nphpt outside <file>\nphpt facts <file>\nphpt random <first seed> <count> <file for the results>\nphpt random <seed>\nphpt turns <seed>\nphpt smallest <seed> <turn>";

fn main() {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match arguments.iter().map(String::as_str).collect::<Vec<_>>().as_slice() {
        ["php", folder, program, count] => check_with_php(Path::new(folder), program, count.parse().expect(USAGE)),
        ["library", program, count] => check::check(program, count.parse().expect(USAGE)),
        ["scripts", program, count] => check::script::check(program, count.parse().expect(USAGE)),
        ["run", file] => print(Path::new(file)),
        ["proof", folder] => prove_as_expected(folder),
        ["proof", folder, "repaired"] => {
            result::record_panics();
            proof::remove_repaired(selection(Path::new(folder)).0);
        }
        ["prove", folder, results] => {
            result::record_panics();
            prove::all(&programs(folder), Path::new(results));
            std::process::exit(0);
        }
        ["random", first, count, results] => {
            let is_sound = random::all(first.parse().expect(USAGE), count.parse().expect(USAGE), Path::new(results));
            std::process::exit(i32::from(!is_sound));
        }
        ["turns", seed] => print!("{}", random::turns(seed.parse().expect(USAGE))),
        ["random", seed] => println!("{}", random::show(seed.parse().expect(USAGE))),
        ["smallest", seed, turn] => println!("{}", random::smallest(seed.parse().expect(USAGE), turn.parse().expect(USAGE))),
        ["facts", file] => println!("{}", prove::facts(&std::fs::read(file).unwrap())),
        ["outside", file] => println!("{}", prove::line(file, &random::with_outside(&std::fs::read(file).unwrap()))),
        ["prove", file] => println!("{}", prove::line(file, &prove::prove(&std::fs::read(file).unwrap(), vec![]))),
        [folder] => check(Path::new(folder), None),
        [folder, results] => check(Path::new(folder), Some(results)),
        _ => println!("{USAGE}"),
    }
}

fn prove_as_expected(folder: &str) {
    result::record_panics();
    let is_as_expected = proof::check(selection(Path::new(folder)).0);
    std::process::exit(i32::from(!is_as_expected));
}

fn programs(folder: &str) -> Vec<Program> {
    selection(Path::new(folder)).0.into_iter().map(|(path, test)| (path, test.code)).collect()
}

fn print(file: &Path) {
    let report = interpreter::run(&std::fs::read(file).unwrap(), &file.to_string_lossy(), &library::Shelf::new());
    std::io::stdout().write_all(&report.printed).unwrap();
    if let Some(unknown) = report.unknown {
        println!("\nunknown in line {}: {}: {}", unknown.line, unknown.kind, unknown.reason);
    }
}

fn check(folder: &Path, results: Option<&str>) {
    let started = Instant::now();
    let (set, refusals) = selection(folder);
    result::record_panics();
    let rows = conformity(&set);
    let (known, other): (Vec<_>, Vec<_>) = rows.into_iter().partition(|row| matches!(row.outcome, Outcome::Equal | Outcome::Unknown { .. }));

    println!("{} of {} tests are in the set.\n\n{}", set.len(), set.len() + refusals.len(), table::excluded(&refusals));
    print!("{}", table::lines(&other));
    let rows: Vec<Row> = known.into_iter().chain(other).collect();
    println!("\n{}\n{}\n{:.1} s", table::by_folder(&rows), table::by_kind(&rows), started.elapsed().as_secs_f64());
    if let Some(results) = results {
        std::fs::write(results, table::lines(&rows)).unwrap();
    }
    std::process::exit(0);
}

fn conformity(set: &[(String, Test)]) -> Vec<Row> {
    parallel(set, &|path, test| result::run(interpreter::run, test.code.clone(), format!("/{}", path.replace(".phpt", ".php")), &test.expected))
}

fn check_with_php(folder: &Path, program: &str, count: usize) {
    let (set, _) = selection(folder);
    let step = (set.len() / count).max(1);
    let chosen: Vec<_> = set.into_iter().step_by(step).take(count).collect();
    let rows = parallel(&chosen, &|path, test| result::compared(&test.expected, &oracle::printed(program, &folder.join(path), &test.code)));

    println!("{}\n{}", table::by_folder(&rows), table::lines(&rows));
}

fn selection(folder: &Path) -> (Vec<(String, Test)>, Vec<String>) {
    let mut files = vec![];
    for tests in FOLDERS {
        collect(&folder.join(tests), &mut files);
    }
    files.sort();
    let (mut set, mut refusals) = (vec![], vec![]);
    for file in files {
        let path = file.strip_prefix(folder).unwrap().to_string_lossy().into_owned();
        if ONLY_BEFORE_8_6.contains(&&*path) {
            refusals.push("PHP 8.6 has a different rule".into());
            continue;
        }
        let test = phpt::read(&std::fs::read(&file).unwrap());
        match test.and_then(|test| rule::refusal(&test).map_or(Ok(test), Err)) {
            Ok(test) => set.push((path, test)),
            Err(reason) => refusals.push(reason),
        }
    }

    (set, refusals)
}

fn collect(folder: &Path, files: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            collect(&path, files);
        } else if path.extension().is_some_and(|extension| extension == "phpt") {
            files.push(path);
        }
    }
}

fn parallel(set: &[(String, Test)], outcome: &(dyn Fn(&str, &Test) -> Outcome + Sync)) -> Vec<Row> {
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..std::thread::available_parallelism().unwrap().get() {
            scope.spawn(|| {
                while let Some((path, test)) = set.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let row = Row { path: path.clone(), outcome: outcome(path, test) };
                    rows.lock().unwrap().push(row);
                }
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by(|left, right| left.path.cmp(&right.path));

    rows
}
