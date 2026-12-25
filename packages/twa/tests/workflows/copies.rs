use crate::colour::colours;
use twa::graph::Colour::{Green, Red};

#[test]
fn a_copy_of_a_built_in_function_is_infected() {
    let package = "<?php
if (!function_exists('uuid_create')) {
    function uuid_create($type) { return 'x'; }
}
";
    let app = "<?php\nfunction run() { return uuid_create(4); }\n";
    let files = [("vendor/copy/copy.php", package), ("app.php", app)];
    assert_eq!(colours(&files, &["run"]), vec![Some(Red)]);
}

#[test]
fn a_class_of_the_project_with_a_built_in_name_is_not_infected() {
    let app = "<?php
class Worker { public function start() { return 5; } }
function run(Worker $worker) { return $worker->start(); }
";
    assert_eq!(colours(&[("app.php", app)], &["run"]), vec![Some(Green)]);
}
