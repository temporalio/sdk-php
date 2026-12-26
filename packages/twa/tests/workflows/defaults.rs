use crate::folder::{Folder, failure};

const LETTER: &str = "<?php
class Letter {
    public function __construct(
        public string $text,
        public DateTimeImmutable $at = new DateTimeImmutable(),
    ) {}
}
";

#[test]
fn the_path_shows_the_line_of_the_default_value() {
    let app = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run(array $xs) {
        return new Letter('');
    }
    #[Temporal\\Workflow\\SignalMethod]
    public function add(array $xs) {
        $letter = new Letter(...$xs);
        array_map($this->show(...), $xs);
    }
    #[Temporal\\Workflow\\QueryMethod]
    public function get(DateTimeImmutable $at) {
        return new Letter('', $at);
    }
    private function show($x, $id = new Id()) {
        return $x;
    }
}
class Id { public function __construct() { uniqid(); } }
";
    let folder = Folder::with(&[("app.php", app), ("letter.php", LETTER)]);
    let expected = "Order::run is red
    letter.php:5 public DateTimeImmutable $at = new DateTimeImmutable(),
        in function Letter::__construct
        calls DateTimeImmutable::__construct
            DateTimeImmutable::__construct (time)
        app.php:6 calls Letter::__construct
        letter.php:5 calls DateTimeImmutable::__construct (time)

Order::add is undecided
    app.php:10 $letter = new Letter(...$xs);
        calls Letter::__construct
            Letter::__construct
        app.php:10 calls Letter::__construct
        letter.php:5 calls DateTimeImmutable::__construct (time)
    app.php:11 array_map($this->show(...), $xs);
        calls array_map
            Order::show
        app.php:11 calls array_map
        array_map calls Order::show
        app.php:17 calls Id::__construct
        app.php:21 calls uniqid (identifiers)

Workflows: 1. Root functions: 1 red, 1 undecided, 1 green. Undecided lines: 2 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}

#[test]
fn the_input_of_a_workflow_can_be_without_the_argument() {
    let app = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
abstract class Order {
    public function __construct(private Letter $letter = new Letter('')) {}
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run(string $id, DateTimeImmutable $at = new DateTimeImmutable()) {
        $this->step(at: $at);
    }
    #[Temporal\\Workflow\\SignalMethod]
    public function add(DateTimeImmutable $at = new DateTimeImmutable('2026-10-01')) {}
    abstract protected function step(DateTimeImmutable $at);
}
class FastOrder extends Order {
    protected function step(DateTimeImmutable $at = new DateTimeImmutable()) {}
}
";
    let folder = Folder::with(&[("app.php", app), ("letter.php", LETTER)]);
    let expected = "Order::__construct is red
    letter.php:5 public DateTimeImmutable $at = new DateTimeImmutable(),
        in function Letter::__construct
        calls DateTimeImmutable::__construct
            DateTimeImmutable::__construct (time)
        app.php:4 calls Letter::__construct
        letter.php:5 calls DateTimeImmutable::__construct (time)

Order::run is red
    app.php:6 public function run(string $id, DateTimeImmutable $at = new DateTimeImmutable()) {
        calls DateTimeImmutable::__construct
            DateTimeImmutable::__construct (time)

Workflows: 1. Root functions: 2 red, 0 undecided, 1 green. Undecided lines: 0 new, 0 trusted. Red lines: 2 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(expected));
}
