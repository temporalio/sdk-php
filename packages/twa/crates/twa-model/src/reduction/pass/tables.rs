use super::links::links;
use super::sorts::Sorts;
use crate::reduction::layer::{Layer, Table};

pub fn of<'a>(layers: &'a [Layer], sort: &'a str) -> impl Iterator<Item = &'a Table> {
    layers.iter().flat_map(|layer| layer.tables).filter(move |table| table.sort == sort)
}

pub fn closure(layers: &[Layer], sorts: &Sorts) -> String {
    let records = Sorts::records();
    let cases: Vec<_> = sorts.names().iter().enumerate().map(|(index, sort)| format!("sort = {index} -> {}", of_sort(layers, sort, sorts))).collect();

    format!(
        "LinksOf(s, link) ==\n    LET n == link % {records}\n        sort == link \\div {records}\n    IN CASE {}\n\n\
         RECURSIVE Reached(_, _, _)\nReached(s, found, front) ==\n    \
         LET next == (UNION {{LinksOf(s, link) : link \\in front}}) \\ found IN\n    \
         IF next = {{}} THEN found ELSE Reached(s, found \\cup next, next)\n\n",
        cases.join("\n         [] ")
    )
}

fn of_sort(layers: &[Layer], sort: &str, sorts: &Sorts) -> String {
    let columns = of(layers, sort).map(|table| column(table, sorts)).filter(|set| set != "{}");
    let beside = layers.iter().flat_map(|layer| layer.beside).filter(|beside| beside.of == sort);
    let sets: Vec<_> = columns.chain(beside.map(|beside| format!("{{{} : i \\in {}(s, n)}}", sorts.link(beside.sort, "i"), beside.operator))).collect();

    if sets.is_empty() { "{}".into() } else { sets.join(" \\cup ") }
}

fn column(table: &Table, sorts: &Sorts) -> String {
    let name = table.column.name;
    let set = links(&table.column.form, &format!("s.{name}[n]"), 0, sorts);
    let is_there = format!("n \\in DOMAIN s.{name}");
    match (table.column.is_optional, table.is_sequence) {
        _ if set == "{}" => set,
        (true, _) => format!("(IF \"{name}\" \\in DOMAIN s /\\ {is_there} THEN {set} ELSE {{}})"),
        (false, false) => format!("(IF {is_there} THEN {set} ELSE {{}})"),
        (false, true) => format!("({set})"),
    }
}
