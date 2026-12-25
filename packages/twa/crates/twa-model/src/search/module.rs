use super::run::Graph;
use crate::checks::{Check, Kind};

pub const FILE: &str = "Search.tla";
pub const BOUND: &str = "the bound: ";
pub const OPERATIONS: &str = "too many operations";
pub const LARGE: &str = "a large graph";
pub const FOUND: &str = "found: ";
pub const TOGETHER: &str = "Together";
pub const LIMIT: &str = "BeforeTheLimit";
const LARGE_STATES: usize = 3_000;

const INVARIANT: &str = "VIEW StateKey\nINVARIANT";
const HEAD: &str = "SPECIFICATION Spec\nCONSTANTS\n    Null = PhpNull\n    Opaque = Opaque\n    Uninitialized = Uninitialized\n";

pub fn module(max_states: usize, certain: &[Check], together: &[&Check]) -> String {
    let certain: String = certain.iter().map(|check| format!("{} == {}\n\n", check.definition(), check.formula)).collect();
    let together: String = together.iter().map(|check| format!("\n    /\\ {0} \\/ Tell(\"{FOUND}{0}\")", check.definition())).collect();

    format!(
        "---- MODULE Search ----\nEXTENDS Model\n\n\
         Bounds == IF state.cut = {{}} THEN {{\"{OPERATIONS}\"}} ELSE state.cut\n\n\
         ASSUME TLCSet(1, {{}})\n\n\
         Tell(text) == text \\in TLCGet(1) \\/ (TLCSet(1, TLCGet(1) \\cup {{text}}) /\\ PrintT(text))\n\n\
         InTheBound == BeforeTheBound \\/ ((\\A bound \\in Bounds : Tell(\"{BOUND}\" \\o bound)) /\\ FALSE)\n\n\
         Counted == TLCGet(\"distinct\") /= {LARGE_STATES} \\/ PrintT(\"{LARGE}\")\n\n\
         {LIMIT} == TLCGet(\"distinct\") < {max_states}\n\n{certain}{TOGETHER} ==\n    /\\ TRUE{together}\n\n====\n"
    )
}

pub fn config(check: &Check, graph: Graph) -> String {
    let question = if check.kind == Kind::Ends { "CONSTANT Told <- Kinds\nPROPERTY" } else { INVARIANT };

    configured(graph, question, check.definition())
}

pub fn together(graph: Graph) -> String {
    configured(graph, INVARIANT, TOGETHER)
}

pub fn with_ways(graph: Graph) -> String {
    configured(graph, "CONSTANT Told <- Named\nPROPERTY", "Asked")
}

fn configured(graph: Graph, question: &str, name: &str) -> String {
    let own = if graph == Graph::Reduced { format!("INVARIANT {LIMIT}\n") } else { "CONSTRAINT Counted\n".into() };

    format!("{HEAD}CONSTRAINT InTheBound\n{own}{question} {name}\n")
}
