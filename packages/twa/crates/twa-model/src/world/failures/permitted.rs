use super::super::implementation::Final;
use super::concrete::{Concrete, different};
use super::rows::{Class, FINAL_CODE, Shape, class, rows};

#[derive(Clone, Debug, PartialEq)]
pub struct Permitted {
    pub shape: Shape,
    pub need: Option<String>,
}

pub fn permitted(limits: &[Concrete]) -> Vec<Permitted> {
    let mut shapes: Vec<Shape> = vec![];
    for shape in limits.iter().flat_map(|own| rows(own.kind)).map(|row| row.0) {
        if !shapes.contains(&shape) {
            shapes.push(shape);
        }
    }
    let of = |shape| {
        let classes: Vec<_> = limits.iter().map(|own| class(shape, own)).collect();
        let need = match classes[0] {
            first if classes.iter().any(|class| *class != first) => Some(mixed(limits)),
            Class::Certain => None,
            Class::Possible(need) => Some(explained(need, &limits[0])),
            Class::Impossible => return None,
        };

        Some(Permitted { shape, need })
    };
    let mut permitted: Vec<_> = shapes.into_iter().filter_map(of).collect();
    permitted.sort_by_key(|kind| kind.need.is_some());

    permitted
}

fn mixed(limits: &[Concrete]) -> String {
    match &*different(limits) {
        "" => "a call that permits it".into(),
        options => format!("a value of {options} that permits it"),
    }
}

fn explained(need: &str, limits: &Concrete) -> String {
    match &limits.thrown.is_final {
        Final::Unknown(reason) if need == FINAL_CODE => format!("{need}, and {reason}"),
        _ => need.into(),
    }
}
