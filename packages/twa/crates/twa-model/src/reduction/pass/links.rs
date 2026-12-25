use super::sorts::Sorts;
use crate::reduction::form::{Case, Field, Form, Tags};

const NONE: &str = "{}";

pub fn operator(name: &str, form: &Form, sorts: &Sorts) -> String {
    let body = if let Form::Tagged(tags) = form { tagged(name, tags, sorts) } else { links(form, "v", 0, sorts) };

    format!("Links_{name}(v) ==\n    {body}\n\n")
}

pub fn links(form: &Form, value: &str, depth: usize, sorts: &Sorts) -> String {
    let item = format!("i{depth}");
    let inner = |form: &Form, value: &str| links(form, value, depth + 1, sorts);
    let each = |inside: String, range: String| match one(&inside) {
        Some(link) => format!("{{{link} : {range}}}"),
        None if inside == NONE => inside,
        None => format!("(UNION {{{inside} : {range}}})"),
    };
    match form {
        Form::To(sort) => format!("{{{}}}", sorts.link(sort, value)),
        Form::Last(_) => NONE.into(),
        Form::Value => format!("(IF {value} = Null THEN {{}} ELSE Links_value({value}))"),
        Form::Named(name) => format!("Links_{name}({value})"),
        Form::Each(form) => each(inner(form, &format!("{value}[{item}]")), format!("{item} \\in DOMAIN {value}")),
        Form::Members(form) => each(inner(form, &item), format!("{item} \\in {value}")),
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

pub fn names(fields: &[Field]) -> String {
    format!("{{{}}}", fields.iter().map(|field| format!("\"{}\"", field.name)).collect::<Vec<_>>().join(", "))
}

fn one(set: &str) -> Option<&str> {
    let inside = set.strip_prefix('{')?.strip_suffix('}')?;

    (!inside.is_empty() && !inside.contains(['{', ',', ':'])).then_some(inside)
}

fn of_fields(fields: &[Field], value: &str, depth: usize, sorts: &Sorts) -> String {
    let (mut single, mut sets) = (vec![], vec![]);
    for field in fields {
        let set = links(&field.form, &format!("{value}.{}", field.name), depth, sorts);
        if field.is_optional {
            sets.push(format!("(IF \"{}\" \\in DOMAIN {value} THEN {set} ELSE {{}})", field.name));
        } else if let Some(link) = one(&set) {
            single.push(link.to_string());
        } else if set != NONE {
            sets.push(set);
        }
    }
    if !single.is_empty() {
        sets.insert(0, format!("{{{}}}", single.join(", ")));
    }

    if sets.is_empty() { NONE.into() } else { sets.join(" \\cup ") }
}

fn tagged(name: &str, tags: &Tags, sorts: &Sorts) -> String {
    let cases: String =
        tags.cases.iter().map(|(tag, fields)| format!("\"{tag}\" \\in DOMAIN v -> {}\n           [] ", of_fields(fields, "v", 0, sorts))).collect();

    format!(
        "IF v = Null THEN {{}}\n    ELSE LET first == SubSeq(ToString(v), 1, 1) IN\n         CASE first = \"[\" -> (CASE {cases}OTHER -> (UNION {{Links_{name}(v[i]) : i \\in DOMAIN v}}))\n           \
         [] first = \"<\" -> (IF SubSeq(ToString(v), 1, 3) = \"<<[\" /\\ \"value\" \\in DOMAIN v[1] THEN {} ELSE UNION {{Links_{name}(v[i]) : i \\in DOMAIN v}})\n           [] OTHER -> {{}}",
        links(&Form::Each(tags.item), "v", 0, sorts),
    )
}
