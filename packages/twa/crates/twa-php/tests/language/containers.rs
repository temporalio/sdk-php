use twa_php::language::changes_object;

#[test]
fn a_method_that_adds_or_removes_data_changes_its_object() {
    let names = ["ArrayObject::append", "SplQueue::dequeue", "SplStack::push", "SplMinHeap::extract", "SplObjectStorage::attach", "DateTime::modify"];

    assert_eq!(names.map(changes_object), [true; 6]);
}

#[test]
fn a_method_that_only_reads_does_not_change_its_object() {
    let names = ["ArrayObject::count", "SplQueue::isEmpty", "SplStack::top", "SplMinHeap::top", "SplObjectStorage::contains", "DateTimeImmutable::modify"];

    assert_eq!(names.map(changes_object), [false; 6]);
}

#[test]
fn a_function_changes_no_object() {
    assert!(!changes_object("append"));
}
