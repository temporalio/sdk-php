use super::kit::{Case, small};

mod pass;
mod pointers;
mod scheduler;
mod server;

fn finds(class: &str, module: &str, old: &str, new: &str, finding: &str) {
    find(&case(class), module, old, new, finding);
}

fn case(class: &str) -> Case {
    small(class, &std::thread::current().name().unwrap().replace("::", "-"))
}

fn find(case: &Case, module: &str, old: &str, new: &str, finding: &str) {
    case.change("Model", "Cancellable == FALSE", "Cancellable == TRUE");
    case.write_pass();
    assert_eq!(case.square(), "");
    case.change(module, old, new);
    assert_eq!(case.square(), finding);
}
