use super::Fact;
use super::links::links;
use super::moved::moved;
use super::sorts::Sorts;
use super::tables;
use crate::reduction::form::{Field, Form};
use crate::reduction::layer::{Layer, Table};

const HELPERS: &str = r"NewNumber(kept, link) == Cardinality(kept \cap (link - (link % RECORDS) + 1)..link)

NewNumbers(kept, none) == [link \in kept \cup none |-> NewNumber(kept, link)]

InOrder(m, first, size) == SelectSeq([i \in 1..size |-> i], LAMBDA i : first + i \in DOMAIN m)

";

pub fn operator(layers: &[Layer], facts: &[Fact], sorts: &Sorts) -> String {
    let settled = layers.iter().filter_map(|layer| layer.settled).fold("s".to_string(), |state, operator| format!("{operator}({state})"));
    let old: String = sorts
        .names()
        .iter()
        .filter_map(|sort| Some(format!("        old_{sort} == InOrder(m, {}, {})\n", sorts.link(sort, "0"), size(layers, sort)?)))
        .collect();
    let changes: Vec<_> = sorts
        .names()
        .iter()
        .flat_map(|sort| tables::of(layers, sort))
        .map(|table| (&table.column, column(table, sorts)))
        .chain(layers.iter().flat_map(|layer| layer.fields).map(|field| (field, moved(&field.form, "@", 0, sorts))))
        .collect();
    let certain: Vec<_> = changes.iter().filter(|(field, _)| !field.is_optional).map(|(field, change)| format!("!.{} = {change}", field.name)).collect();
    let mut optional = String::new();
    let mut result = "reduced".to_string();
    for (field, change) in changes.iter().filter(|(field, _)| field.is_optional) {
        let next = format!("with_{}", field.name);
        optional += &format!("        {next} == IF \"{0}\" \\in DOMAIN {result} THEN [{result} EXCEPT !.{0} = {change}] ELSE {result}\n", field.name);
        result = next;
    }

    format!(
        r"{}WithNewNumbers(s, m) ==
    LET
{old}        reduced == [s EXCEPT {}]
{optional}    IN {result}

Roots(s) == {}

Evidence(s) == {}

None == {}

RECURSIVE NumbersIn(_, _)
NumbersIn(settled, evidence) ==
    LET roots == (Roots(settled) \cup evidence) \ None IN
    NewNumbers(Reached(settled, roots \cup None, roots) \ None, None)

RECURSIVE WithoutFinished(_, _)
WithoutFinished(settled, evidence) == WithNewNumbers(settled, NumbersIn(settled, evidence))

SettledState(s) == {settled}

Numbers(s) == NumbersIn(SettledState(s), Evidence(s))

Small(s) == WithoutFinished(SettledState(s), Evidence(s))
",
        HELPERS.replace("RECORDS", &Sorts::records().to_string()),
        certain.join(",\n                              "),
        roots(layers, sorts),
        self::facts(facts, sorts),
        sorts.none(),
    )
}

fn size(layers: &[Layer], sort: &str) -> Option<String> {
    let last = layers.iter().flat_map(|layer| layer.fields).find(|field| matches!(field.form, Form::Last(name) if name == sort));
    let sequence = tables::of(layers, sort).find(|table| table.is_sequence).map(|table| format!("Len(s.{})", table.column.name));

    sequence.or(tables::of(layers, sort).next().and(last).map(|field| format!("s.{}", field.name)))
}

fn column(table: &Table, sorts: &Sorts) -> String {
    let old = format!("old_{}", table.sort);
    let value = moved(&table.column.form, &format!("@[{old}[i]]"), 0, sorts);

    if table.is_sequence {
        format!("[i \\in DOMAIN {old} |-> {value}]")
    } else {
        format!("[i \\in {{i \\in DOMAIN {old} : {old}[i] \\in DOMAIN @}} |-> {value}]")
    }
}

fn roots(layers: &[Layer], sorts: &Sorts) -> String {
    let field = |field: &Field| {
        let set = links(&field.form, &format!("s.{}", field.name), 0, sorts);
        (set != "{}").then(|| if field.is_optional { format!("(IF \"{}\" \\in DOMAIN s THEN {set} ELSE {{}})", field.name) } else { set })
    };
    let records = |(sort, operator): &(&str, &str)| format!("{{{} : i \\in {operator}(s)}}", sorts.link(sort, "i"));

    layers.iter().flat_map(|layer| layer.fields.iter().filter_map(field).chain(layer.roots.iter().map(records))).collect::<Vec<_>>().join(" \\cup ")
}

fn facts(facts: &[Fact], sorts: &Sorts) -> String {
    let sets: Vec<_> = facts.iter().map(|fact| format!("{{{} : i \\in {}}}", sorts.link(fact.sort, "i"), fact.numbers)).collect();

    if sets.is_empty() { "{}".into() } else { sets.join(" \\cup ") }
}
