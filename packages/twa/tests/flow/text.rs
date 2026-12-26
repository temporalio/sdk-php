use twa::flow::{
    Action, Argument, Call, Case, Check, Element, Kind, Loop, Name, Question, Reads, Step, Test,
    Throw, Try, Value,
};
use twa::graph::FunctionId;
use twa::php::Project;

pub fn text(project: &Project, function: FunctionId) -> String {
    let tree = project.tree(function).expect("the function has a tree");
    let writer = Writer { project, function };
    let mut text = String::new();
    writer.steps(&tree.steps, 0, &mut text);
    text
}

struct Writer<'p> {
    project: &'p Project,
    function: FunctionId,
}

impl Writer<'_> {
    fn steps(&self, steps: &[Step], depth: usize, text: &mut String) {
        for step in steps {
            self.step(step, depth, text);
        }
    }

    fn step(&self, step: &Step, depth: usize, text: &mut String) {
        let mut line = |line: &str| {
            text.push_str(&"  ".repeat(depth));
            text.push_str(line);
            text.push('\n');
        };
        let at = step.line;
        match &step.action {
            Action::Choice(choice) => {
                line(&format!("{at} if {}", self.test(&choice.test)));
                self.steps(&choice.then, depth + 1, text);
                self.block("else", &choice.otherwise, depth, text);
            }
            Action::Switch(cases) => {
                line(&format!("{at} switch"));
                for case in cases {
                    self.case(case, depth + 1, text);
                }
            }
            Action::Loop(repeat) => {
                line(&format!("{at} {}", self.kind(repeat)));
                self.steps(&repeat.body, depth + 1, text);
                self.block("next", &repeat.next, depth, text);
            }
            Action::Try(attempt) => {
                line(&format!("{at} try"));
                self.attempt(attempt, depth, text);
            }
            action => line(&format!("{at} {}", self.action(action))),
        }
    }

    fn block(&self, title: &str, steps: &[Step], depth: usize, text: &mut String) {
        if !steps.is_empty() {
            text.push_str(&format!("{}{title}\n", "  ".repeat(depth)));
            self.steps(steps, depth + 1, text);
        }
    }

    fn case(&self, case: &Case, depth: usize, text: &mut String) {
        let title = case.check.as_ref().map(|check| self.check(check));
        let title = title.map_or("default".to_string(), |check| format!("case {check}"));
        text.push_str(&format!("{}{} {title}\n", "  ".repeat(depth), case.line));
        self.steps(&case.body, depth + 1, text);
    }

    fn attempt(&self, attempt: &Try, depth: usize, text: &mut String) {
        self.steps(&attempt.body, depth + 1, text);
        for catch in &attempt.catches {
            let name = catch.name.as_ref().map(name).unwrap_or_default();
            let title = format!("{} catch {} {name}", catch.line, catch.classes.join("|"));
            text.push_str(&format!("{}{}\n", "  ".repeat(depth), title.trim_end()));
            self.steps(&catch.body, depth + 1, text);
        }
        self.block("finally", &attempt.last, depth, text);
    }

    fn kind(&self, repeat: &Loop) -> String {
        match &repeat.kind {
            Kind::Endless => "loop".to_string(),
            Kind::While(check) => format!("while {}", self.check(check)),
            Kind::DoWhile(check) => format!("do while {}", self.check(check)),
            Kind::Each(check) => format!("each {}", self.check(check)),
        }
    }

    fn action(&self, action: &Action) -> String {
        match action {
            Action::Call(call) => self.call(call),
            Action::Yield(yielded) => {
                let word = if yielded.is_from {
                    "yield from"
                } else {
                    "yield"
                };
                format!("~{} {word} {}", yielded.number, self.value(&yielded.value))
            }
            Action::Write(write) => {
                let sign = if write.adds { "[] =" } else { " =" };
                format!("{}{sign} {}", name(&write.name), self.value(&write.value))
            }
            Action::Return { value, reads } => {
                format!("return {}{}", self.value(value), read(reads))
            }
            Action::Throw(Throw::New(classes)) => format!("throw {}", classes.join("|")),
            Action::Throw(Throw::Caught(depth)) => format!("throw caught {depth}"),
            Action::Throw(Throw::NotKnown) => "throw ?".to_string(),
            Action::Break(levels) => format!("break {levels}"),
            Action::Continue(levels) => format!("continue {levels}"),
            Action::Label(label) => format!("label {label}"),
            Action::Jump(label) => format!("goto {label}"),
            Action::NotKnown(reason) => format!("not known: {reason}"),
            Action::Choice(_) | Action::Switch(_) | Action::Loop(_) | Action::Try(_) => {
                unreachable!("a step with steps has its own text")
            }
        }
    }

    fn call(&self, call: &Call) -> String {
        let graph = &self.project.graph;
        let rows = graph.calls_at(self.function, call.site);
        let row = rows.last().expect("a call has a row in the graph");
        let arguments = call.arguments.iter().enumerate();
        let arguments = arguments.map(|(index, given)| self.given(index, given));
        let arguments: Vec<_> = arguments.collect();
        let object = call.object.as_ref();
        let object = object.map_or(String::new(), |object| {
            format!(" on {}", self.value(object))
        });
        let called = &graph.call(*row).name;
        format!("#{} {called}({}){object}", call.site, arguments.join(", "))
    }

    fn given(&self, index: usize, argument: &Argument) -> String {
        let value = self.element(&argument.value);
        if argument.position as usize == index {
            value
        } else {
            format!("{}: {value}", argument.position)
        }
    }

    fn element(&self, element: &Element) -> String {
        match element {
            Element::One(value) => self.value(value),
            Element::Each(value) => format!("...{}", self.value(value)),
        }
    }

    fn value(&self, value: &Value) -> String {
        match value {
            Value::Call(site) => format!("#{site}"),
            Value::Yield(number) => format!("~{number}"),
            Value::Name(value) => name(value),
            Value::Item(value) => format!("{}[]", self.value(value)),
            Value::List(items) => {
                let items: Vec<_> = items.iter().map(|item| self.element(item)).collect();
                format!("[{}]", items.join(", "))
            }
            Value::Function(functions) => {
                let functions = functions.iter();
                let name = |function: &FunctionId| &self.project.graph.function(*function).name;
                let names: Vec<_> = functions.map(|function| name(function).as_str()).collect();
                names.join("|")
            }
            Value::Plain => "_".to_string(),
            Value::NotKnown => "?".to_string(),
        }
    }

    fn check(&self, check: &Check) -> String {
        if check.steps.is_empty() {
            return self.test(&check.test);
        }
        let mut text = String::new();
        self.steps(&check.steps, 0, &mut text);
        let steps: Vec<_> = text.lines().collect();
        format!("{{{}}} {}", steps.join("; "), self.test(&check.test))
    }

    fn test(&self, test: &Test) -> String {
        match test {
            Test::Ask(question) => asked(question),
            Test::Both(first, second) => {
                format!("({} and {})", self.test(first), self.check(second))
            }
            Test::Either(first, second) => {
                format!("({} or {})", self.test(first), self.check(second))
            }
        }
    }
}

fn asked(question: &Question) -> String {
    let word = if question.answer { "" } else { "not " };
    format!("{word}`{}`{}", question.key, read(&question.reads))
}

fn read(reads: &Reads) -> String {
    let names = reads.names.iter().map(name);
    let calls = reads.calls.iter().map(|site| format!("#{site}"));
    let reads: Vec<_> = names.chain(calls).collect();
    if reads.is_empty() {
        String::new()
    } else {
        format!(" <{}>", reads.join(", "))
    }
}

fn name(name: &Name) -> String {
    match name {
        Name::Local(name) => name.clone(),
        Name::Field(name) => format!("this.{name}"),
        Name::Static { class, name } => format!("{class}::{name}"),
        Name::Made(number) => format!("%{number}"),
    }
}
