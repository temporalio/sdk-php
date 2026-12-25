use mago_syntax::cst::{ArrayElement, Expression};

pub fn targets<'a, 'arena>(expression: &'a Expression<'arena>) -> Vec<&'a Expression<'arena>> {
    let elements = match expression.unparenthesized() {
        Expression::Array(array) => &array.elements,
        Expression::List(list) => &list.elements,
        target => return vec![target],
    };
    let targets = elements.iter().flat_map(|element| match element {
        ArrayElement::KeyValue(pair) => targets(pair.value),
        ArrayElement::Value(value) => targets(value.value),
        _ => vec![],
    });
    targets.collect()
}
