use crate::facts::Facts;
use crate::rule::{Definition, Found, Rule};

const CLASSES: [&str; 3] = ["React\\EventLoop\\Loop::", "React\\EventLoop\\Factory::", "Revolt\\EventLoop::"];
const CALLS: [&str; 6] = ["Amp\\async", "Amp\\delay", "pcntl_alarm", "pcntl_async_signals", "pcntl_signal", "register_tick_function"];
const FIBER: &str = "Fiber::__construct";
const RESUME: &str = "the code that calls Fiber::resume()";
const OF_FIBER: &str = "The code that resumes the fiber decides the order, and the history does not contain it. Use Workflow::async().";

pub struct NativeLoop;

impl Rule for NativeLoop {
    fn definition(&self) -> Definition {
        Definition {
            code: "native-loop",
            reason: "native loop",
            message: "It runs code at a time that the history does not contain. Use Workflow::timer(), Workflow::async() or a signal method.",
            covers_packages: true,
        }
    }

    fn check(&self, facts: &Facts<'_>) -> Vec<Found> {
        let loops = facts.outer_calls(is_loop).into_iter().map(|(context, line, construct)| Found::in_code(context, line, construct));
        let fibers = facts.outer_calls(|call| call.eq_ignore_ascii_case(FIBER)).into_iter();
        let fibers = fibers.map(|(context, line, construct)| Found {
            message: Some(OF_FIBER),
            unknown: Some(RESUME.into()),
            ..Found::in_code(context, line, construct)
        });

        loops.chain(fibers).collect()
    }
}

fn is_loop(call: &str) -> bool {
    let is_of = |class: &&str| call.get(..class.len()).is_some_and(|own| own.eq_ignore_ascii_case(class));

    CLASSES.iter().any(is_of) || CALLS.iter().any(|name| call.eq_ignore_ascii_case(name))
}
