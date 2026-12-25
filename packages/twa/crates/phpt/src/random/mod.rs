mod flow;
mod make;
mod shrink;
mod tree;

use crate::prove::{self, End};
use make::Maker;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use tree::Tree;

const OUTSIDE: &str = include_str!("outside.php");
const TURNS: u64 = 4;

fn text(tree: &Tree) -> String {
    let mut text = String::new();
    tree.write(&mut text);

    text
}

fn outside(turn: u64) -> Vec<u8> {
    OUTSIDE.replace("SEED", &(turn * 7919 + 17).to_string()).into_bytes()
}

pub fn with_outside(code: &[u8]) -> End {
    let is_sound = |end: &End| matches!(end, End::Proved(proof, _) if proof.is_analysed && proof.violation.is_none());
    let mut ends = prove::turns(code, (0..40).map(outside).collect());
    let position = ends.iter().position(|end| !is_sound(end)).unwrap_or(0);

    ends.swap_remove(position)
}

fn wrong(code: &str, turn: u64) -> Option<String> {
    match prove::prove(code.as_bytes(), outside(turn)) {
        End::Proved(proof, _) => proof.violation.map(|violation| violation.claim.to_string()),
        End::Panic => Some("panic".into()),
        End::Time => None,
    }
}

fn made(seed: u64) -> Tree {
    let mut maker = Maker::new(seed);

    if seed.is_multiple_of(2) { maker.flow() } else { maker.program() }
}

pub fn show(seed: u64) -> String {
    text(&made(seed))
}

pub fn smallest(seed: u64, turn: u64) -> String {
    let tree = made(seed);
    let Some(claim) = wrong(&text(&tree), turn) else { return "no violation".into() };
    let tree = shrink::shrink(tree, &|tree| wrong(&text(tree), turn).as_deref() == Some(&claim));
    let code = text(&tree);

    format!("{code}\n{}", prove::line(&format!("{seed}/{turn}"), &prove::prove(code.as_bytes(), outside(turn))))
}

pub fn turns(seed: u64) -> String {
    let ends = prove::turns(show(seed).as_bytes(), (0..TURNS).map(outside).collect());
    let lines = ends.iter().enumerate().map(|(turn, end)| prove::line(&format!("{seed}/{turn}"), end) + "\n");

    lines.collect()
}

fn turns_in_a_process(seed: u64) -> String {
    let program = std::env::current_exe().unwrap();
    let output = Command::new(program).args(["turns", &seed.to_string()]).output().unwrap();
    if !output.status.success() {
        return format!("stopped\t{seed}/0\n");
    }

    String::from_utf8(output.stdout).unwrap()
}

pub fn all(first: u64, count: u64, results: &Path) -> bool {
    let next = AtomicU64::new(first);
    let lines = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..4 {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= first + count {
                        break;
                    }
                    let turns = turns_in_a_process(seed);
                    lines.lock().unwrap().push(turns);
                }
            });
        }
    });
    let mut lines = lines.into_inner().unwrap();
    lines.sort();
    let text = lines.concat();
    let wrong: Vec<_> = text.lines().filter(|line| ["violation", "panic", "stopped"].iter().any(|end| line.starts_with(end))).collect();
    println!("{} of {} runs are wrong\n{}", wrong.len(), text.lines().count(), wrong.join("\n"));
    std::fs::write(results, &text).unwrap();

    wrong.is_empty()
}
