use crate::colour::all_are;
use crate::folder::{Folder, failure};
use twa::graph::Colour::{Green, Red};

#[test]
fn a_construct_with_an_effect_is_infected() {
    all_are(
        Red,
        &[
            "echo $x;",
            "?><?= $x ?><?php",
            "print $x;",
            "exit;",
            "exit(1);",
            "die('x');",
            "return include 'x.php';",
            "return include_once 'x.php';",
            "return require 'x.php';",
            "return require_once 'x.php';",
            "return `ls $x`;",
        ],
    );
}

#[test]
fn a_global_array_is_infected() {
    all_are(
        Red,
        &[
            "return $_ENV['x'];",
            "return $_SERVER['x'] ?? null;",
            "return isset($_GET['x']);",
            "return \"{$_POST['x']}\";",
            "return $_COOKIE;",
            "return $_REQUEST;",
            "$_SESSION['x'] = 1;",
            "return $_FILES;",
            "return $GLOBALS['x'];",
        ],
    );
}

#[test]
fn a_different_construct_is_clean() {
    all_are(
        Green,
        &[
            "return $_env['x'] ?? $GLOBAL ?? null;",
            "return isset($x) && empty($x);",
            "return \"$x\";",
        ],
    );
}

#[test]
fn the_end_of_a_red_path_names_the_kind() {
    let app = "<?php
#[Temporal\\Workflow\\WorkflowInterface]
class Order {
    #[Temporal\\Workflow\\WorkflowMethod]
    public function run() {
        echo 5;
    }
    #[Temporal\\Workflow\\SignalMethod]
    public function add() {
        return $this->key();
    }
    #[Temporal\\Workflow\\QueryMethod]
    public function show(array $items) {
        return array_rand($items);
    }
    private function key() {
        return $_ENV['KEY'];
    }
}
";
    let expected = "Order::run is red
    app.php:6 echo 5;
        calls echo
            echo (output)

Order::add is red
    app.php:17 return $_ENV['KEY'];
        in function Order::key
        calls $_ENV
            $_ENV (the host)
        app.php:10 calls Order::key
        app.php:17 calls $_ENV (the host)

Order::show is red
    app.php:14 return array_rand($items);
        calls array_rand
            array_rand (random numbers)

Workflows: 1. Root functions: 3 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 3 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(Folder::with(&[("app.php", app)]).check(), failure(expected));
}
