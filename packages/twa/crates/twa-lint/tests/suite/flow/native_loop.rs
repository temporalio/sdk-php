use super::lint;

fn run(name: &str, body: &str) -> Vec<String> {
    lint(name, &format!("#[WorkflowMethod] function run() {{\n{body} yield Workflow::timer(1); }} }}"))
}

#[test]
fn an_event_loop_of_an_absent_package_is_found() {
    assert_eq!(run("loop-react", "\\React\\EventLoop\\Loop::addTimer(5, fn () => 1);"), ["3: native loop React\\EventLoop\\Loop::addTimer()"]);
    assert_eq!(run("loop-factory", "\\React\\EventLoop\\Factory::create();"), ["3: native loop React\\EventLoop\\Factory::create()"]);
    assert_eq!(run("loop-revolt", "\\Revolt\\EventLoop::run();"), ["3: native loop Revolt\\EventLoop::run()"]);
    assert_eq!(run("loop-async", "\\Amp\\async(fn () => 1);"), ["3: native loop Amp\\async()"]);
    assert_eq!(run("loop-delay", "\\Amp\\delay(5);"), ["3: native loop Amp\\delay()"]);
}

#[test]
fn an_event_loop_with_a_closure_of_the_workflow_is_found() {
    assert_eq!(
        run("loop-this", "\\React\\EventLoop\\Loop::addTimer(5, function () { $this->own = 1; });"),
        ["3: native loop React\\EventLoop\\Loop::addTimer()"]
    );
}

#[test]
fn a_signal_of_the_process_is_found() {
    assert_eq!(run("loop-signals", "pcntl_async_signals(true);"), ["3: native loop pcntl_async_signals()"]);
    assert_eq!(run("loop-signal", "pcntl_signal(14, fn () => 1);"), ["3: native loop pcntl_signal()"]);
    assert_eq!(run("loop-alarm", "pcntl_alarm(5);"), ["3: native loop pcntl_alarm()"]);
    assert_eq!(run("loop-tick", "register_tick_function(fn () => 1);"), ["3: native loop register_tick_function()"]);
}

#[test]
fn a_fiber_is_possible() {
    assert_eq!(run("loop-fiber", "$own = new \\Fiber(fn () => 1);"), ["3: native loop new Fiber() through the code that calls Fiber::resume()"]);
}

#[test]
fn a_loop_in_a_private_method_is_found() {
    let members = "#[WorkflowMethod] function run() { $this->go(); yield Workflow::timer(1); } private function go() {\n\\Revolt\\EventLoop::run(); } }";

    assert_eq!(lint("loop-private", members), ["3: native loop Revolt\\EventLoop::run()"]);
}

#[test]
fn a_loop_in_another_class_is_found() {
    let members =
        "#[WorkflowMethod] function run() { (new Pool())->go(); yield Workflow::timer(1); } } class Pool { function go() {\n\\Revolt\\EventLoop::run(); } }";

    assert_eq!(lint("loop-class", members), ["3: native loop Revolt\\EventLoop::run()"]);
}

#[test]
fn the_calls_of_the_sdk_are_permitted() {
    assert_eq!(run("loop-sdk", "yield Workflow::async(fn () => yield Workflow::timer(1));"), [""; 0]);
}

#[test]
fn a_loop_that_a_run_cannot_reach_is_permitted() {
    assert_eq!(run("loop-dead", "if (false) { \\Revolt\\EventLoop::run(); }"), [""; 0]);
}
