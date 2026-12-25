use twa_ir::graph::{Constant, FunctionId, Key, Name, Site};
use twa_ir::value::{Atom, Content, LIMIT, Shape, Value};

fn object(step: usize) -> Content {
    let site = Site { function: FunctionId(0), block: 0, step: u32::try_from(step).unwrap(), part: 0 };

    Content::atom(Atom::Object(site, Name::from("Order")))
}

fn joined(steps: impl IntoIterator<Item = usize>) -> Content {
    let mut content = Content::default();
    for step in steps {
        content.join(&object(step), &mut vec![]);
    }

    content
}

#[test]
fn join_over_the_limit_does_not_depend_on_the_order() {
    assert_eq!(joined(0..=LIMIT), joined((0..=LIMIT).rev()));
    assert_eq!(joined(0..=LIMIT), joined((0..=LIMIT).chain(0..=LIMIT)));
}

#[test]
fn join_over_the_limit_changes_nothing_the_second_time() {
    let mut content = joined(0..=LIMIT);

    assert!(!content.join(&object(0), &mut vec![]));
}

#[test]
fn join_over_the_limit_gives_each_object_away() {
    let mut lost = vec![];
    let mut content = joined(0..=LIMIT);
    content.join(&object(LIMIT + 1), &mut lost);

    assert_eq!(lost, object(LIMIT + 1).atoms());
}

const ITEMS: i64 = 32;

fn array(key: i64) -> Content {
    let mut shape = Shape::default();
    shape.set(Some(&Key::Int(key)), Value::constant(Constant::Int(1)), &mut vec![]);

    Content::shape(shape)
}

fn joined_arrays(keys: impl IntoIterator<Item = i64>) -> Content {
    let mut content = array(0);
    for key in keys {
        content.join(&array(key), &mut vec![]);
    }

    content
}

#[test]
fn join_of_many_items_does_not_depend_on_the_order() {
    assert_eq!(joined_arrays(0..=ITEMS), joined_arrays((0..=ITEMS).rev()));
}

#[test]
fn join_of_many_items_changes_nothing_the_second_time() {
    let mut content = joined_arrays(0..=ITEMS);

    assert!(!content.join(&array(1), &mut vec![]));
}
