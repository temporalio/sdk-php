mod compute;
mod context;
mod create;
mod generate;
mod interpret;
mod number;
mod outside;
mod place;
mod snapshots;
mod steps;
mod value;

use crate::program::Program;
use generate::{CONSTRUCTORS, METHODS};
use interpret::Interpreter;
use number::Numbers;
use snapshots::Snapshots;
use std::collections::{BTreeMap, HashMap};
use twa_ir::questions::Compared;
use twa_ir::value::Source;
use twa_ir::values::Engine;

const PROGRAMS: u64 = 4000;
const RUNS: u64 = 8;
const LIMITS: [u64; 4] = [40_000, 60, 20, 5];
const RARE: [u64; 13] = [
    13_197,
    152_461,
    286_879,
    419_795,
    1_258_099,
    1_307_126,
    1_376_038,
    2_337_018,
    3_585_272,
    3_669_730,
    CONSTRUCTORS + 32_674,
    CONSTRUCTORS + 1_105_605,
    CONSTRUCTORS + 2_106_698,
];

fn print(program: &Program) -> String {
    program.routines.iter().map(|(id, routine)| format!("{id:?} {routine}\n")).collect()
}

fn check(seed: u64, visits: u64) {
    let program = generate::program(seed);
    let entry = program.entry();
    let mut engine = Engine::within(visits, &program, std::slice::from_ref(&entry));
    assert!(engine.is_stable(), "one more turn changes a fact");
    let mut snapshots = engine.ask(Snapshots::default());
    snapshots.set_left_out(engine.left_out());
    snapshots.set_marked(&Source::Argument(entry.function, 0), engine.links());
    for run in 0..RUNS {
        let mut interpreter = Interpreter {
            program: &program,
            snapshots: &snapshots,
            numbers: Numbers::new(seed * RUNS + run + 1),
            things: vec![],
            coroutines: BTreeMap::new(),
            globals: HashMap::new(),
            outside: vec![],
            budget: 300,
            depth: 0,
            is_refused: false,
            removes: false,
            hidden: 0,
        };
        interpreter.start(&entry);
    }
}

#[test]
fn real_values_are_inside_the_calculated_values() {
    let first = std::env::var("SEED").ok().and_then(|seed| seed.parse().ok());
    let all = (1..=PROGRAMS).flat_map(|seed| [seed, CONSTRUCTORS + seed, METHODS + seed]).chain(RARE);
    for seed in first.map_or_else(|| all.collect(), |seed| vec![seed]) {
        for visits in LIMITS {
            if let Err(error) = std::panic::catch_unwind(|| check(seed, visits)) {
                println!("{}", print(&generate::program(seed)));
                println!("seed {seed} visits {visits}");
                std::panic::resume_unwind(error);
            }
        }
    }
}

#[test]
fn output_is_the_same_both_times() {
    let output = |seed: u64| {
        let program = generate::program(seed);
        let mut engine = Engine::new(&program, &[program.entry()]);
        let compared = engine.ask(Compared::default());

        format!("{compared:?} {:?} {:?}", engine.links(), engine.bound())
    };
    for seed in (1..=PROGRAMS / 10).flat_map(|seed| [seed, CONSTRUCTORS + seed, METHODS + seed]) {
        assert_eq!(output(seed), output(seed), "seed {seed}");
    }
}
