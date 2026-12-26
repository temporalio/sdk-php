use super::given::{PROGRAM, folder};
use crate::folder::{Folder, failure, success};
use std::path::Path;
use std::process::Command;
use twa::run::{Answer, run_model};

const REVIEW: &str = "<?php
namespace App;

use Temporal\\Workflow;
use Temporal\\Workflow\\{UpdateMethod, WorkflowInterface, WorkflowMethod};

#[\\Temporal\\Activity\\ActivityInterface]
interface Desk
{
    public function inspect(string $text);
    public function tell(string $name);
    public function close();
}

#[WorkflowInterface]
final class ReviewWorkflow
{
    private $desk;

    public function __construct()
    {
        $this->desk = Workflow::newActivityStub(Desk::class);
    }

    #[WorkflowMethod]
    public function review(string $text)
    {
        try {
            yield $this->desk->inspect($text);
        } finally {
            yield $this->desk->close();
        }
    }

    #[UpdateMethod]
    public function accept(string $name)
    {
        yield $this->desk->tell($name);
    }
}

#[WorkflowInterface]
final class ArchiveWorkflow
{
    #[WorkflowMethod]
    public function store($shelf)
    {
        yield Workflow::timer(60);
        yield $shelf;
        yield $shelf->close();
    }
}

#[WorkflowInterface]
final class LetterWorkflow
{
    #[WorkflowMethod]
    public function send()
    {
        yield Workflow::timer(60);
    }
}
";

fn answer(folder: &Folder) -> Answer {
    run_model(folder.path(), Path::new(PROGRAM)).expect("an answer")
}

#[test]
fn a_project_without_workflows_is_a_success() {
    let folder = Folder::with(&[("app.php", "<?php echo 1;")]);
    assert_eq!(answer(&folder), success("The project has no workflows.\n"));
}

#[test]
fn a_report_shows_the_order_of_events() {
    let folder = folder(&[("app.php", REVIEW)]);
    let expected = "\
App\\ReviewWorkflow::review is red
    the workflow ends while the update handler accept still runs
        1. app.php:29 starts inspect
               yield $this->desk->inspect($text);
        2. app.php:29 inspect fails
        3. app.php:31 starts close
               yield $this->desk->close();
        4. app.php:36 the update accept comes
               public function accept(string $name)
        5. app.php:38 starts tell
               yield $this->desk->tell($name);
        6. app.php:31 close fails
               yield $this->desk->close();
        7. app.php:31 the workflow fails with this error
        8. app.php:38 the update handler accept still runs
               yield $this->desk->tell($name);
    the cleanup after a cancel cannot start, because its scope is cancelled
        1. app.php:29 starts inspect
               yield $this->desk->inspect($text);
        2. app.php:29 the workflow is cancelled
        3. app.php:31 cannot start close: the scope is cancelled
               yield $this->desk->close();

App\\ArchiveWorkflow::store is undecided
    the tool does not know each step
        app.php:50 yield $shelf->close();
            the value comes from code that is not known

Workflows: 3. 1 red, 1 undecided, 1 green.
";
    assert_eq!(answer(&folder), failure(expected));
}

#[test]
fn the_program_has_a_command_for_the_orders() {
    let folder = Folder::with(&[("app.php", "<?php echo 1;")]);
    let mut program = Command::new(PROGRAM);
    let output = program.arg("model").arg(folder.path()).output();
    let output = output.expect("the program runs");
    let text = String::from_utf8_lossy(&output.stdout).into_owned();
    assert_eq!(text, "The project has no workflows.\n");
    assert_eq!(output.status.code(), Some(0));
}
