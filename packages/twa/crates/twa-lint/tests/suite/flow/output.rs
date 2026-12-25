use super::lint;

fn run(name: &str, body: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run() {{\n{body} }}\nfunction isFirst() {{ return !Workflow::isReplaying(); }} }}"))
}

#[test]
fn a_write_of_each_run_is_found() {
    assert_eq!(run("output-each", "if (Workflow::getInfo()->attempt === 1) { error_log('a'); }"), ["3: output error_log()"]);
}

#[test]
fn a_write_of_the_first_run_is_permitted() {
    assert_eq!(run("output-first", "if (!Workflow::isReplaying()) { error_log('a'); }"), [""; 0]);
    assert_eq!(run("output-first-same", "if (Workflow::isReplaying() === false) { echo 'a'; }"), [""; 0]);
    assert_eq!(run("output-first-short", "Workflow::isReplaying() || error_log('a');"), [""; 0]);
}

#[test]
fn a_write_behind_a_method_that_asks_for_the_first_run_is_permitted() {
    assert_eq!(run("output-first-method", "if ($this->isFirst()) { error_log('a'); }"), [""; 0]);
}

#[test]
fn a_write_behind_a_variable_that_asks_for_the_first_run_is_permitted() {
    assert_eq!(run("output-first-variable", "$isFirst = !Workflow::isReplaying(); yield Workflow::timer(1); if ($isFirst) { error_log('a'); }"), [""; 0]);
}

#[test]
fn a_write_after_an_early_return_of_a_replay_is_permitted() {
    let members = "#[WorkflowMethod] function run() { $this->log('a'); yield Workflow::timer(1); }\nfunction log($text) { if (Workflow::isReplaying()) { return; } error_log($text); } }";

    assert_eq!(lint("output-first-return", members), [""; 0]);
}

#[test]
fn a_write_of_a_replay_is_found() {
    assert_eq!(run("output-replay", "if (Workflow::isReplaying()) { error_log('a'); }"), ["3: output error_log()"]);
    assert_eq!(run("output-replay-method", "if (!$this->isFirst()) { error_log('a'); }"), ["3: output error_log()"]);
}

#[test]
fn a_write_beside_the_question_is_found() {
    assert_eq!(run("output-beside", "if (!Workflow::isReplaying()) { $a = 1; } error_log('a');"), ["3: output error_log()"]);
    assert_eq!(run("output-or", "if (!Workflow::isReplaying() || Workflow::getInfo()->attempt === 1) { error_log('a'); }"), ["3: output error_log()"]);
}

#[test]
fn a_method_that_writes_in_the_first_run_and_in_each_run_is_found() {
    let members = "#[WorkflowMethod] function run() { if (!Workflow::isReplaying()) { $this->log('a'); }\n$this->log('b'); }\nfunction log($text) { error_log($text); } }";

    assert_eq!(lint("output-both", members), ["4: output error_log()"]);
}

#[test]
fn the_result_of_a_write_that_goes_out_of_the_first_run_is_found() {
    let body = "$files = ''; if (!Workflow::isReplaying()) {\n$files = shell_exec('ls'); }\nyield Workflow::executeActivity('send', [$files]);";

    assert_eq!(run("output-goes-out", body), ["4: output shell_exec()"]);
}

#[test]
fn the_lines_of_a_program_that_go_out_of_the_first_run_are_found() {
    let body = "$lines = []; if (!Workflow::isReplaying()) {\nexec('ls', $lines); }\nyield Workflow::executeActivity('send', $lines);";

    assert_eq!(run("output-lines-go-out", body), ["4: output exec()"]);
}

#[test]
fn the_result_of_a_write_that_stays_in_the_first_run_is_permitted() {
    let body = "if (!Workflow::isReplaying()) { $files = shell_exec('ls'); if ($files !== null) { error_log($files); } }";

    assert_eq!(run("output-stays", body), [""; 0]);
}

#[test]
fn an_input_of_the_first_run_is_found() {
    let body = "$text = ''; if (!Workflow::isReplaying()) {\n$text = file_get_contents('a'); }\nyield Workflow::executeActivity('send', [$text]);";

    assert_eq!(run("output-input", body), ["4: input file_get_contents()"]);
}

#[test]
fn a_command_of_the_first_run_is_a_finding_of_the_replay_only() {
    assert_eq!(run("output-command", "if (!Workflow::isReplaying()) { error_log('a'); yield Workflow::timer(1); }"), ["3: replay Workflow::isReplaying()"]);
}

#[test]
fn a_write_of_the_first_run_in_a_helper_class_is_permitted() {
    let members = "#[WorkflowMethod] function run() { $desk = new Desk(); $desk->remind('a'); yield Workflow::timer(1); } }\nclass Desk { function remind($text) { if (!Workflow::isReplaying()) { error_log(sprintf('a %s', $text)); } } }";

    assert_eq!(lint("output-helper", members), [""; 0]);
}
