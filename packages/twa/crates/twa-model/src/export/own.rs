use std::rc::Rc;
use twa_ir::graph::{Instruction, Meaning, Nothing, Operand, Row, Step};
use twa_ir::values::CONSTANT;

pub(super) const COPY: &str = "#copy";
pub(super) const CAPTURE: &str = "#capture";
pub(super) const WITH: &str = "#with";
pub(super) const ROUND: &str = "#round";
pub(super) const OVER: &str = "#over";
pub(super) const IS: &str = "#is";
pub(super) const HAS_CLASS: &str = "#has_class";
pub(super) const KNOWN: &str = "#known";
pub(super) const KNOWN_OPPOSITE: &str = "#known_opposite";
pub(super) const OPPOSITE: &str = "#opposite";
pub(super) const GUESS: &str = "#guess";
pub(super) const CUT: &str = "#cut";
pub(super) const LIST: &str = "#list";
pub(super) const UNKNOWN: &str = "#unknown";
pub(super) const RAISED: &str = "#raised";
pub(super) const MAY_RAISE: &str = "#may_raise";
pub(super) const RAISES: &str =
    "[Assuming({s}, \"exception\") EXCEPT !.choices = Append(@, [event |-> \"raise\", call |-> {0}, class |-> {1}, place |-> {2}])]";
pub(super) const TRUSTS: &str = "Once({s}, \"claim\", [event |-> \"claim\", name |-> {2}])";
pub(super) const PLACED: &str = "#placed";
pub(super) const ASSUME: &str = "#assume";
const GIVEN: &str = "#given ";
const CHANGING: &str = "#changing ";

const TEXTS: [(&str, &str); 15] = [
    (COPY, "{0}"),
    (CONSTANT, "{0}"),
    (CAPTURE, "{0}.vars[{1}]"),
    (WITH, "With({0}, {1}, {2})"),
    (ROUND, "{0} + (IF {1} = Opaque THEN 1 ELSE 0)"),
    (OVER, "{0} > 2"),
    (IS, "{0}.pc = {1}"),
    (HAS_CLASS, "ClassOf({s}, {0}) \\in {{+}}"),
    (KNOWN, "(IF {0} = Null THEN {1} ELSE {0})"),
    (KNOWN_OPPOSITE, "(IF {0} = Null THEN {1} ELSE ~{0})"),
    (OPPOSITE, "~{0}"),
    (MAY_RAISE, "(IF \"exception\" \\in {s}.guessed THEN FALSE ELSE Opaque)"),
    (PLACED, "([place |-> {1}] @@ {0})"),
    (UNKNOWN, "{0} = Opaque"),
    (RAISED, "{0} \\notin {Null, Opaque}"),
];

pub(super) fn row(name: &str) -> Rc<Row> {
    let meaning = if name == COPY { Meaning::Copy } else { Meaning::Other };

    Rc::new(Row { number: usize::MAX, name: name.into(), meaning, fold: None, can_throw: false })
}

pub(super) fn compute(name: &str, operands: Vec<Operand>) -> Instruction<Nothing> {
    Instruction::Compute(row(name), operands)
}

pub(super) fn placed(error: Operand, place: &str) -> Instruction<Nothing> {
    compute(PLACED, vec![error, Operand::text(place)])
}

pub(super) fn given(text: &str) -> String {
    format!("{GIVEN}{text}")
}

pub(super) fn changing(text: &str) -> String {
    format!("{CHANGING}{text}")
}

pub(super) fn change(row: &Row) -> Option<&str> {
    row.name.strip_prefix(CHANGING)
}

pub(super) fn text(name: &str) -> Option<&str> {
    name.strip_prefix(GIVEN).or_else(|| TEXTS.iter().find(|text| text.0 == name).map(|text| text.1))
}

pub(super) fn is_own(row: &Row) -> bool {
    row.name.starts_with('#')
}

pub(super) fn is(step: &Step<Nothing>, name: &str) -> bool {
    matches!(&step.instruction, Instruction::Compute(row, _) if &*row.name == name)
}
