use super::kit::with_installed_sdk;
use super::{HEAD, found, lint};

const OPTIONS: &str = "\\Temporal\\Activity\\ActivityOptions::new()->withStartToCloseTimeout(5)";

fn run(name: &str, body: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run() {{\n{body} }} }}"))
}

fn run_with_installed_sdk(name: &str, body: &str) -> Vec<String> {
    found(&with_installed_sdk(name, &format!("{HEAD}#[WorkflowMethod] function run() {{\n{body} }} }}")))
}

#[test]
fn a_value_in_the_result_is_not_compared() {
    assert_eq!(run("env-result", "return getenv('A');"), [""; 0]);
}

#[test]
fn a_value_in_the_arguments_is_not_compared() {
    assert_eq!(run("env-argument", "yield Workflow::executeActivity('send', [getenv('A')]);"), [""; 0]);
}

#[test]
fn a_value_in_the_task_queue_is_not_compared() {
    assert_eq!(run("env-queue", &format!("yield Workflow::executeActivity('send', [], {OPTIONS}->withTaskQueue(getenv('A')));")), [""; 0]);
}

#[test]
fn a_value_in_an_object_that_unknown_code_gets_is_not_compared() {
    let body = format!("$own = {OPTIONS}->withTaskQueue((string) getenv('A'));\n$own = absent($own); yield Workflow::executeActivity('send', [], $own);");

    assert_eq!(run("env-unknown-object", &body), [""; 0]);
}

#[test]
fn the_name_of_an_activity_is_compared() {
    assert_eq!(run("env-name", "yield Workflow::executeActivity(getenv('A'));"), ["3: environment getenv()"]);
}

#[test]
fn the_id_of_an_activity_is_compared() {
    assert_eq!(run("env-id", &format!("yield Workflow::executeActivity('send', [], {OPTIONS}->withActivityId(getenv('A')));")), ["3: environment getenv()"]);
}

#[test]
fn the_id_of_a_child_is_compared() {
    let options = "\\Temporal\\Workflow\\ChildWorkflowOptions::new()->withWorkflowId(getenv('A'))";

    let body = format!("yield Workflow::executeChildWorkflow('send', [], {options});");

    assert_eq!(run("env-child", &body), ["3: environment getenv()"]);
    assert_eq!(run_with_installed_sdk("env-child-installed", &body), ["3: environment getenv()"]);
}

#[test]
fn the_id_of_a_child_before_two_other_options_is_compared() {
    let options = "\\Temporal\\Workflow\\ChildWorkflowOptions::new()->withWorkflowId(getenv('A'))->withStaticSummary('a')->withTaskQueue('b')";

    assert_eq!(run("env-child-options", &format!("yield Workflow::executeChildWorkflow('send', [], {options});")), ["3: environment getenv()"]);
}

#[test]
fn the_task_queue_of_a_child_before_two_other_options_is_not_compared() {
    let options = "\\Temporal\\Workflow\\ChildWorkflowOptions::new()->withTaskQueue(getenv('A'))->withStaticSummary('a')->withWorkflowId('b')";

    assert_eq!(run("env-child-queue", &format!("yield Workflow::executeChildWorkflow('send', [], {options});")), [""; 0]);
}

#[test]
fn a_value_that_two_copies_of_an_object_keep_is_compared() {
    let copies = "class Order { public $name = 'send'; public $size; public $color; \
        function name($name) { $copy = clone $this; $copy->name = $name; return $copy; } \
        function size($size) { $copy = clone $this; $copy->size = $size; return $copy; } \
        function color($color) { $copy = clone $this; $copy->color = $color; return $copy; } }";
    let members = |body: &str| format!("#[WorkflowMethod] function run() {{\n$own = {body}; yield Workflow::executeActivity($own->name); }} }}\n{copies}");

    assert_eq!(lint("env-copies", &members("(new Order)->name(getenv('A'))->size(1)->color(2)")), ["3: environment getenv()"]);
    assert_eq!(lint("env-copies-replaced", &members("(new Order)->name(getenv('A'))->size(1)->name('b')")), [""; 0]);
}

#[test]
fn the_id_in_the_cancel_of_another_workflow_is_compared() {
    let execution = "new \\Temporal\\Workflow\\WorkflowExecution(getenv('A'))";

    assert_eq!(run("env-cancel", &format!("yield Workflow::newUntypedExternalWorkflowStub({execution})->cancel();")), ["3: environment getenv()"]);
}

#[test]
fn the_name_of_a_version_is_compared() {
    assert_eq!(run("env-version", "yield Workflow::getVersion(getenv('A'), 1, 2);"), ["3: environment getenv()"]);
}

#[test]
fn the_time_of_a_timer_is_not_compared() {
    assert_eq!(run("env-timer", "yield Workflow::timer((int) getenv('A'));"), [""; 0]);
}

#[test]
fn the_condition_of_a_wait_with_a_time_is_compared() {
    assert_eq!(run("env-wait-time", "yield Workflow::awaitWithTimeout(5, fn () => getenv('A') === 'a');"), ["3: environment getenv()"]);
}

#[test]
fn the_time_of_a_wait_is_not_compared() {
    assert_eq!(run("env-time", "yield Workflow::awaitWithTimeout((int) getenv('A'), fn () => false);"), [""; 0]);
}

#[test]
fn a_global_variable_that_a_condition_reads_is_compared() {
    assert_eq!(run("env-global", "if ($GLOBALS['region']) { yield Workflow::timer(1); }"), ["3: environment global $region"]);
}

#[test]
fn a_condition_that_sends_a_command_is_compared() {
    assert_eq!(run("env-condition", "if (getenv('A')) { yield Workflow::timer(1); }"), ["3: environment getenv()"]);
}

#[test]
fn a_condition_that_only_writes_a_log_is_not_compared() {
    assert_eq!(run("env-log", "if (getenv('A')) { Workflow::getLogger()->info('a'); } yield Workflow::timer(1);"), [""; 0]);
}

#[test]
fn an_end_before_a_command_is_compared() {
    assert_eq!(run("env-end", "if (getenv('A')) { return 1; } yield Workflow::timer(1);"), ["3: environment getenv()"]);
}

#[test]
fn an_error_before_a_command_is_compared() {
    assert_eq!(run("env-error", "if (!getenv('A')) { throw new \\LogicException; } yield Workflow::timer(1);"), ["3: environment getenv()"]);
}

#[test]
fn the_number_of_commands_is_compared() {
    assert_eq!(run("env-number", "for ($i = 0; $i < (int) getenv('A'); $i++) { yield Workflow::timer(1); }"), ["3: environment getenv()"]);
}

#[test]
fn the_result_of_an_activity_is_recorded() {
    let body = "$sent = yield Workflow::executeActivity('send', [getenv('A')]); if ($sent) { yield Workflow::timer(1); }";

    assert_eq!(run("env-recorded", body), [""; 0]);
}

#[test]
fn the_value_of_a_side_effect_is_recorded() {
    let body = "$own = yield Workflow::sideEffect(fn () => getenv('A')); if ($own) { yield Workflow::timer(1); }";

    assert_eq!(run("env-side-effect", body), [""; 0]);
}

#[test]
fn the_condition_of_a_wait_is_compared() {
    assert_eq!(run("env-wait", "yield Workflow::await(fn () => getenv('A') === 'a');"), ["3: environment getenv()"]);
}

#[test]
fn a_value_that_a_handler_keeps_for_a_wait_is_compared() {
    let members = "private $own; #[WorkflowMethod] function run() { yield Workflow::await(fn () => $this->own); }\n\
        #[SignalMethod] function go() { $this->own = getenv('A'); } }";

    assert_eq!(lint("env-handler", members), ["3: environment getenv()"]);
}

#[test]
fn a_value_that_unknown_code_changes_is_possible() {
    assert_eq!(
        run("env-unknown", "yield Workflow::executeActivity(absent(getenv('A')));"),
        ["3: environment getenv() through the function Greetings\\Flow\\absent"]
    );
}

fn order(name: &str, body: &str) -> Vec<String> {
    lint(
        name,
        &format!(
            "#[WorkflowMethod] function run() {{\n$own = new Order; {body} yield Workflow::executeActivity($own->name); }} }}\nclass Order {{ public $name = 'send'; }}"
        ),
    )
}

#[test]
fn a_field_that_unknown_code_can_change_later_is_possible() {
    assert_eq!(order("env-field-later", "$own->name = getenv('A'); absent($own);"), ["3: environment getenv() through the function Greetings\\Flow\\absent"]);
}

#[test]
fn a_field_that_unknown_code_can_change_before_is_possible() {
    assert_eq!(
        order("env-field-before", "absent($own); $own->name = getenv('A');"),
        ["3: environment getenv() through a property of an object that is not known"]
    );
}

#[test]
fn the_list_of_the_environment_has_the_same_rule() {
    assert_eq!(run("env-list", "if ($_ENV['A']) { yield Workflow::timer(1); }\nreturn $_ENV['B'];"), ["3: environment $_ENV"]);
}

#[test]
fn a_write_to_the_list_of_the_environment_is_shared() {
    assert_eq!(run("env-write", "$_ENV['A'] = 1;"), ["3: shared state $_ENV"]);
}

#[test]
fn a_time_that_also_decides_a_command_is_compared() {
    let body = "$time = (int) getenv('A'); yield Workflow::timer($time); if ($time > 5) { yield Workflow::timer(1); }";

    assert_eq!(run("env-time", body), ["3: environment getenv()"]);
}

#[test]
fn a_condition_that_sends_a_command_without_a_wait_is_compared() {
    assert_eq!(run("env-upsert", "if (getenv('A')) { Workflow::upsertMemo(['a' => 1]); }"), ["3: environment getenv()"]);
}

#[test]
fn a_condition_that_selects_a_wait_is_compared() {
    let body = "$one = Workflow::timer(1); $two = Workflow::timer(2); $any = getenv('A') ? $one : $two; yield $any; yield Workflow::timer(3);";

    assert_eq!(run("env-select", body), ["3: environment getenv()"]);
}

const SETTINGS: &str = "class Settings { static bool $isFast = false; static int $time = 5; }";
const BOOT: &str = "class Boot { function boot() { Settings::$isFast = true; Settings::$time = 9; } }";

#[test]
fn a_static_property_that_other_code_writes_and_a_condition_reads_is_compared() {
    let members = format!("#[WorkflowMethod] function run() {{\nif (Settings::$isFast) {{ yield Workflow::timer(5); }} }} }} {SETTINGS} {BOOT}");

    assert_eq!(lint("env-static", &members), ["3: environment Greetings\\Flow\\Settings::$isFast"]);
}

#[test]
fn a_static_property_that_other_code_writes_is_permitted_in_options() {
    let options = "\\Temporal\\Activity\\ActivityOptions::new()->withStartToCloseTimeout(Settings::$time)";
    let members = format!("#[WorkflowMethod] function run() {{\nyield Workflow::executeActivity('send', [], {options}); }} }} {SETTINGS} {BOOT}");

    assert_eq!(lint("env-static-options", &members), [""; 0]);
}

#[test]
fn a_static_property_that_nothing_writes_is_a_constant() {
    let members = format!("#[WorkflowMethod] function run() {{\nif (Settings::$isFast) {{ yield Workflow::timer(5); }} }} }} {SETTINGS}");

    assert_eq!(lint("env-static-constant", &members), [""; 0]);
}

#[test]
fn a_static_property_of_another_class_with_the_same_name_is_not_the_property() {
    let other = "class Other { static bool $isFast = false; static function set() { self::$isFast = true; } }";
    let members = format!("#[WorkflowMethod] function run() {{\nif (Settings::$isFast) {{ yield Workflow::timer(5); }} }} }} {SETTINGS} {other}");

    assert_eq!(lint("env-static-other", &members), [""; 0]);
}

#[test]
fn a_static_property_that_the_workflow_writes_is_shared_state() {
    let members = format!(
        "#[WorkflowMethod] function run() {{\nSettings::$isFast = !Settings::$isFast;\nif (Settings::$isFast) {{ yield Workflow::timer(5); }} }} }} {SETTINGS} {BOOT}"
    );

    assert_eq!(lint("env-static-shared", &members), ["3: shared state Greetings\\Flow\\Settings::$isFast"]);
}

#[test]
fn a_list_whose_items_the_environment_selects_is_compared() {
    let body = "$own = array_filter([1, 2, 3], fn (int $one) => $one < (int) getenv('A')); foreach ($own as $one) { yield Workflow::timer($one); }";

    assert_eq!(run("env-filter", body), ["3: environment getenv()"]);
}

#[test]
fn a_list_whose_items_a_constant_selects_is_not_compared() {
    let body =
        "$own = array_filter([1, 2, 3], function (int $one) { $old = getenv('A'); return $one < 2; }); foreach ($own as $one) { yield Workflow::timer($one); }";

    assert_eq!(run("env-filter-constant", body), [""; 0]);
}

#[test]
fn a_list_that_a_condition_makes_longer_is_compared() {
    let body = "$own = []; foreach ([1, 2] as $one) { if (getenv('A')) { $own[] = $one; } } if (count($own) > 1) { yield Workflow::timer(1); }";

    assert_eq!(run("env-longer", body), ["3: environment getenv()"]);
}

#[test]
fn a_list_that_a_condition_makes_shorter_is_compared() {
    let members = "#[WorkflowMethod] function run(array $own) {\nforeach ($own as $key => $one) { if (getenv('A')) { unset($own[$key]); } } \
        if (count($own) > 1) { yield Workflow::timer(1); } } }";

    assert_eq!(lint("env-shorter", members), ["3: environment getenv()"]);
}

#[test]
fn a_different_key_of_a_map_that_a_condition_changes_is_not_compared() {
    let members =
        "#[WorkflowMethod] function run(array $own, int $one) {\nif (getenv('A')) { $own['a'] = $one; } yield Workflow::executeActivity($own['name']); } }";

    assert_eq!(lint("env-other-key", members), [""; 0]);
}

#[test]
fn an_order_that_the_environment_decides_is_compared() {
    let body = "$own = [3, 1, 2]; usort($own, fn (int $one, int $two) => (int) getenv('A')); if ($own[0] > 1) { yield Workflow::timer(1); }";

    assert_eq!(run("env-order", body), ["3: environment getenv()"]);
}

#[test]
fn the_answer_of_a_sort_is_not_compared() {
    let body = "$own = [3, 1, 2]; if (usort($own, fn (int $one, int $two) => (int) getenv('A'))) { yield Workflow::timer(1); }";

    assert_eq!(run("env-order-answer", body), [""; 0]);
}

#[test]
fn a_value_of_a_generator_is_compared() {
    let members = "#[WorkflowMethod] function run() {\nforeach ($this->own() as $one) { if ($one) { yield Workflow::timer(1); } } }\n\
        private function own() { yield getenv('A'); } }";

    assert_eq!(lint("env-generator", members), ["4: environment getenv()"]);
}

#[test]
fn an_array_of_the_values_of_a_generator_is_compared() {
    let members = "#[WorkflowMethod] function run() {\n$all = iterator_to_array($this->own()); if ($all[0]) { yield Workflow::timer(1); } }\n\
        private function own() { yield getenv('A'); } }";

    assert_eq!(lint("env-generator-array", members), ["4: environment getenv()"]);
}

#[test]
fn a_list_with_all_values_of_a_generator_is_compared() {
    let members = "#[WorkflowMethod] function run() {\n$all = [...$this->own()]; if ($all[0]) { yield Workflow::timer(1); } }\n\
        private function own() { yield getenv('A'); } }";

    assert_eq!(lint("env-generator-spread", members), ["4: environment getenv()"]);
}

#[test]
fn the_number_of_the_values_of_a_generator_is_not_compared() {
    let members = "#[WorkflowMethod] function run() {\nforeach ($this->own() as $one) { yield Workflow::timer(1); } }\n\
        private function own() { yield getenv('A'); } }";

    assert_eq!(lint("env-generator-number", members), [""; 0]);
}

fn run_with_seats(name: &str, body: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run(array $seats) {{ $ids = array_map('spl_object_id', $seats);\n$other = new \\stdClass(); {body} }} }}"))
}

#[test]
fn an_object_number_that_is_only_an_array_key_is_possible() {
    let combined =
        "$unique = array_values(array_combine($ids, $seats)); foreach ($unique as $index => $seat) { if ($index % 2) { yield Workflow::timer(1); } }";
    let flipped = "if (count(array_flip($ids)) > 1) { yield Workflow::timer(1); }";
    let asked = "$seen = [1 => true]; if (isset($seen[spl_object_id($other)])) { yield Workflow::timer(1); }";
    let named = "$seen = [spl_object_hash($other) => true]; if (array_key_exists(spl_object_hash($this), $seen)) { yield Workflow::timer(1); }";
    let doubt = "the number of an object as an array key";

    assert_eq!(run_with_seats("number-combined", combined), [format!("2: environment spl_object_id() through {doubt}")]);
    assert_eq!(run_with_seats("number-flipped", flipped), [format!("2: environment spl_object_id() through {doubt}")]);
    assert_eq!(run_with_seats("number-asked", asked), [format!("3: environment spl_object_id() through {doubt}")]);
    assert_eq!(run_with_seats("number-named", named), [format!("3: environment spl_object_hash() through {doubt}")]);
}

#[test]
fn an_object_number_that_a_command_reads_is_certain() {
    let order = "if ($ids[0] > $ids[1]) { yield Workflow::timer(1); }";
    let text = "yield Workflow::executeActivity('send-' . $ids[0]);";
    let sorted = "sort($ids); if ($ids[0] === spl_object_id($other)) { yield Workflow::timer(1); }";
    let rest = "$names = ['a', 'b']; yield Workflow::executeActivity($names[$ids[0] % 2]);";

    assert_eq!(run_with_seats("number-order", order), ["2: environment spl_object_id()"]);
    assert_eq!(run_with_seats("number-text", text), ["2: environment spl_object_id()"]);
    assert_eq!(run_with_seats("number-sorted", sorted), ["2: environment spl_object_id()", "3: environment spl_object_id()"]);
    assert_eq!(run_with_seats("number-rest", rest), ["2: environment spl_object_id()"]);
}

#[test]
fn an_object_number_that_leaves_an_array_key_is_certain() {
    let sorted = "$byId = array_combine($ids, $seats); ksort($byId); foreach ($byId as $seat) { yield Workflow::executeActivity($seat); }";
    let read = "foreach (array_flip($ids) as $id => $position) { if ($id % 2) { yield Workflow::timer(1); } }";
    let listed = "$keys = array_keys(array_flip($ids)); if ($keys[0] < 9) { yield Workflow::timer(1); }";
    let text = "yield Workflow::executeActivity(json_encode(array_flip($ids)));";

    assert_eq!(run_with_seats("number-key-sorted", sorted), ["2: environment spl_object_id()"]);
    assert_eq!(run_with_seats("number-key-read", read), ["2: environment spl_object_id()"]);
    assert_eq!(run_with_seats("number-key-listed", listed), ["2: environment spl_object_id()"]);
    assert_eq!(run_with_seats("number-key-text", text), ["2: environment spl_object_id()"]);
}
