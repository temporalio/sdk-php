use super::links::names;
use super::sorts::Sorts;
use crate::reduction::form::{Case, Field, Form, Tags};

const SAME: &str = "@";

pub fn operator(name: &str, form: &Form, sorts: &Sorts) -> String {
    let body = if let Form::Tagged(tags) = form { tagged(name, tags, sorts) } else { moved(form, "v", 0, sorts) };

    format!("Moved_{name}(m, v) ==\n    {body}\n\n")
}

pub fn moved(form: &Form, value: &str, depth: usize, sorts: &Sorts) -> String {
    let item = format!("i{depth}");
    let inner = |form: &Form, value: &str| moved(form, value, depth + 1, sorts);
    match form {
        Form::To(sort) => format!("m[{}]", sorts.link(sort, value)),
        Form::Last(sort) => format!("Cardinality(DOMAIN m \\cap {})", sorts.range(sort)),
        Form::Value => format!("(IF {value} = Null THEN {value} ELSE Moved_value(m, {value}))"),
        Form::Named(name) => format!("Moved_{name}(m, {value})"),
        Form::Each(form) => format!("[{item} \\in DOMAIN {value} |-> {}]", inner(form, &format!("{value}[{item}]"))),
        Form::Members(form) => format!("{{{} : {item} \\in {value}}}", inner(form, &item)),
        Form::Fields(fields) => of_fields(fields, value, depth, sorts),
        Form::By(tag, cases) => {
            let case = |case: &Case| format!("{} -> {}", case.holds(&format!("{value}.{tag}")), of_fields(case.fields, value, depth, sorts));
            format!("CASE {}", cases.iter().map(case).collect::<Vec<_>>().join("\n      [] "))
        }
        Form::Exact(fields, other) => {
            format!("IF DOMAIN {value} = {} THEN {} ELSE {}", names(fields), of_fields(fields, value, depth, sorts), inner(other, value))
        }
        Form::Tagged(_) => panic!("a tagged form needs a name"),
    }
}

pub fn of_fields(fields: &[Field], value: &str, depth: usize, sorts: &Sorts) -> String {
    let change = |field: &&Field| format!("!.{} = {}", field.name, moved(&field.form, SAME, depth, sorts));
    let certain: Vec<_> = fields.iter().filter(|field| !field.is_optional).map(|field| change(&field)).collect();
    let all: Vec<_> = fields.iter().map(|field| change(&field)).collect();
    let with = |changes: &[String]| if changes.is_empty() { value.to_string() } else { format!("[{value} EXCEPT {}]", changes.join(", ")) };
    match fields.iter().filter(|field| field.is_optional).collect::<Vec<_>>().as_slice() {
        [] => with(&certain),
        [field] => format!("(IF \"{}\" \\in DOMAIN {value} THEN {} ELSE {})", field.name, with(&all), with(&certain)),
        _ => panic!("a record has one optional field"),
    }
}

fn tagged(name: &str, tags: &Tags, sorts: &Sorts) -> String {
    let cases: String =
        tags.cases.iter().map(|(tag, fields)| format!("\"{tag}\" \\in DOMAIN v -> {}\n           [] ", of_fields(fields, "v", 0, sorts))).collect();

    format!(
        "IF v = Null THEN v\n    ELSE LET first == SubSeq(ToString(v), 1, 1) IN\n         CASE first = \"[\" -> (CASE {cases}OTHER -> [i \\in DOMAIN v |-> Moved_{name}(m, v[i])])\n           \
         [] first = \"<\" -> (IF SubSeq(ToString(v), 1, 3) = \"<<[\" /\\ \"value\" \\in DOMAIN v[1] THEN {} ELSE [i \\in DOMAIN v |-> Moved_{name}(m, v[i])])\n           [] OTHER -> v",
        moved(&Form::Each(tags.item), "v", 0, sorts),
    )
}
