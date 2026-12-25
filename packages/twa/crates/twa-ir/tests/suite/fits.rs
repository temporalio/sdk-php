use twa_ir::graph::{Constant, FunctionId, Site};
use twa_ir::value::{Atom, Classes, Content, Fit, Kinds};

struct Shop;

impl Classes for Shop {
    fn is_a(&self, class: &str, parent: &str) -> bool {
        class == parent || (class, parent) == ("Refund", "Order")
    }
}

const NULL: Constant = Constant::Null;

fn all<const N: usize>(parts: [Content; N]) -> Content {
    let mut all = Content::default();
    for part in parts {
        all.join(&part, &mut vec![]);
    }

    all
}

fn object(class: &str) -> Content {
    Content::atom(Atom::Object(Site { function: FunctionId(0), block: 0, step: 0, part: 0 }, class.into()))
}

fn check(value: &Content, wanted: &Content, expected: &Content, can_fail: bool) {
    let fit: Fit = value.fit(wanted, &Shop);

    assert_eq!(fit.content, *expected);
    assert_eq!(fit.can_fail, can_fail);
}

#[test]
fn value_that_fits_stays() {
    let array = Content::any_of(Kinds::ARRAY);

    check(&array, &array, &array, false);
    check(&object("Refund"), &Content::instance("Order".into()), &object("Refund"), false);
    check(&Content::instance("Refund".into()), &Content::instance("Order".into()), &Content::instance("Refund".into()), false);
}

#[test]
fn unknown_value_takes_the_type() {
    let array = Content::any_of(Kinds::ARRAY);
    let order = Content::instance("Order".into());

    check(&Content::any(), &array, &array, true);
    check(&Content::any(), &order, &order, true);
    check(&Content::any(), &Content::any(), &Content::any(), false);
}

#[test]
fn null_fits_only_a_type_with_null() {
    let array = Content::any_of(Kinds::ARRAY);
    let optional = all([array.clone(), Content::constant(NULL)]);

    check(&Content::constant(NULL), &array, &Content::default(), true);
    check(&optional, &optional, &optional, false);
}

#[test]
fn scalar_becomes_a_scalar_of_the_type() {
    let text = Content::any_of(Kinds::TEXT);

    check(&Content::constant(Constant::Int(5)), &text, &text, true);
    check(&Content::any(), &Content::bool(), &Content::bool(), true);
    check(&Content::constant(Constant::Int(5)), &Content::any_of(Kinds::ARRAY), &Content::default(), true);
}

#[test]
fn integer_becomes_a_float_without_an_error() {
    let float = Content::any_of(Kinds::FLOAT);

    check(&Content::constant(Constant::Int(5)), &float, &float, false);
}

#[test]
fn object_can_become_a_text() {
    let text = Content::any_of(Kinds::TEXT);

    check(&object("Order"), &text, &text, true);
    check(&Content::any_of(Kinds::FUNCTION), &text, &Content::default(), true);
}

#[test]
fn object_of_a_class_without_a_known_relation_stays_and_can_fail() {
    check(&object("Order"), &Content::instance("Total".into()), &object("Order"), true);
    check(&Content::instance("Order".into()), &Content::instance("Total".into()), &Content::instance("Order".into()), true);
}

#[test]
fn value_over_the_limit_stays_over_the_limit() {
    let site = |step| Site { function: FunctionId(0), block: 0, step, part: 0 };
    let mut many = Content::constant(NULL);
    many.join(&Content::atoms_of((0..9).map(|step| Atom::Object(site(step), "Order".into()))), &mut vec![]);
    let mut content = many.fit(&Content::instance("Order".into()), &Shop).content;
    content.join(&object("Order"), &mut vec![]);

    assert_eq!(content.classes(), ["Order".into()]);
    assert_eq!(content.atoms(), []);
}
