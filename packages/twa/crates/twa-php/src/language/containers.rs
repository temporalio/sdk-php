use super::classes::is_a;

const CHANGES: [(&str, &[&str]); 9] = [
    ("ArrayIterator", SORTED),
    ("ArrayObject", SORTED),
    ("DateTime", &["add", "modify", "setDate", "setISODate", "setMicrosecond", "setTime", "setTimestamp", "setTimezone", "sub"]),
    ("SplDoublyLinkedList", &["add", "dequeue", "enqueue", "offsetSet", "offsetUnset", "pop", "push", "shift", "unshift"]),
    ("SplFixedArray", &["offsetSet", "offsetUnset", "setSize"]),
    ("SplHeap", &["extract", "insert"]),
    ("SplObjectStorage", &["addAll", "attach", "detach", "offsetSet", "offsetUnset", "removeAll", "removeAllExcept"]),
    ("SplPriorityQueue", &["extract", "insert"]),
    ("WeakMap", &["offsetSet", "offsetUnset"]),
];
const SORTED: &[&str] = &["append", "asort", "exchangeArray", "ksort", "natcasesort", "natsort", "offsetSet", "offsetUnset", "uasort", "uksort"];

pub fn changes_object(name: &str) -> bool {
    name.split_once("::").is_some_and(|(class, method)| CHANGES.iter().any(|(container, methods)| methods.contains(&method) && is_a(class, container)))
}
