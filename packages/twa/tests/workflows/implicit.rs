use crate::folder::{Folder, failure};

const SHELF: &str = "<?php
namespace App;

class Shelf implements \\IteratorAggregate {
    private static array $books = [];
    public static function add($book) { self::$books[] = $book; }
    public function getIterator(): \\Iterator {
        return new \\ArrayIterator(self::$books);
    }
}
";

const ORDER: &str = "<?php
namespace App;

#[\\Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[\\Temporal\\Workflow\\WorkflowMethod]
    public function run(Shelf $shelf) {
        foreach ($shelf as $book) {}
    }
}
";

#[test]
fn a_walk_over_an_object_reads_the_static_state_of_its_iterator() {
    let folder = Folder::with(&[("src/Shelf.php", SHELF), ("src/Order.php", ORDER)]);
    let expected = "App\\Order::run is red
    src/Shelf.php:8 return new \\ArrayIterator(self::$books);
        in function App\\Shelf::getIterator
        calls App\\Shelf::$books
            App\\Shelf::$books (static state)
        src/Order.php:8 calls App\\Shelf::getIterator
        src/Shelf.php:8 reads App\\Shelf::$books (static state)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}
