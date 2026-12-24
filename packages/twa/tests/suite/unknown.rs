use crate::generated::{COUNT_VARIABLE, Random};
use crate::support::everystate::{Graph, Specification};
use crate::support::{command, mask, options, plain_events, project};
use indexmap::{IndexMap, IndexSet};
use serde_json::{Value, json};
use std::collections::HashSet;
use std::ops::Range;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use twa::oracle::{Exploration, Host, explore};
use twa::{Cases, Error, Model, ModelOptions, Outcome, Project};

const KNOWN_SEEDS: Range<u64> = 0..8;
const UNKNOWN_SEEDS: Range<u64> = 4..17;
const WORKERS: usize = 4;
const YIELDS: usize = 3;
const HANDLER_YIELDS: usize = 2;
const MAIN_CONDITIONS: usize = 5;
const HANDLER_CONDITIONS: usize = 2;
const RUNS: usize = 40;
const SECONDS: u64 = 20;
const MEGABYTES: u32 = 4096;
const VALUES: usize = 3;
const DEPTH: usize = 2;
const STOPPED_LOOP: &str = "The model does not run more than ";

const MEMBERS: &str = "private $state = null;
private bool $changed = false;

private function isAbove(float $limit): bool
{
return $this->level > $limit;
}

private function isSet(): bool
{
return $this->state !== null;
}

private function lower(): void
{
$this->level = $this->level - 1.0;
}

";
const ORDER: &str = "<?php

namespace Unknown;

final class Order
{
    public function __construct(
        public float $total,
    ) {}

    public function discount(): void
    {
        $this->total = $this->total - 1.0;
    }
}
";
const CART: &str = "<?php

namespace Unknown;

final class Cart
{
    public function __construct(
        public Order $order,
    ) {}
}
";

type Shape = (&'static str, fn(&mut Generator) -> (String, String));

const PERIOD: u64 = 10;
const SHAPES: [Shape; 7] = [
    ("texts", Generator::texts),
    ("precedence", Generator::precedence),
    ("changed", Generator::changed),
    ("held", Generator::held),
    ("awaited", Generator::awaited),
    ("rounds", Generator::rounds),
    ("computed", Generator::computed),
];

#[derive(Clone, Copy, PartialEq)]
enum Data {
    Known,
    Unknown,
}

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Number,
    Mixed,
    List,
    Time,
    Count,
}

struct Generator {
    random: Random,
    data: Data,
    variables: Vec<(String, Kind)>,
    counters: HashSet<String>,
    yields: usize,
    conditions: usize,
    next: usize,
    in_loop: bool,
    in_switch: bool,
    in_main: bool,
}

struct Program {
    shape: &'static str,
    source: String,
    messages: Value,
}

fn workflow(class: &str, data: Data, body: &str, handler: &str) -> String {
    let (number, zero) = if data == Data::Known { ("int", "0") } else { ("float", "0.0") };
    format!(
        "<?php\n\ndeclare(strict_types=1);\n\nnamespace Unknown;\n\nuse Temporal\\Activity\\ActivityOptions;\nuse Temporal\\Common\\RetryOptions;\nuse Temporal\\Workflow;\nuse Temporal\\Workflow\\SignalMethod;\nuse Temporal\\Workflow\\UpdateMethod;\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class {class}\n{{\nprivate $work;\nprivate {number} $level = {zero};\nprivate int $count = 0;\n\npublic function __construct()\n{{\n$this->work = Workflow::newActivityStub({work}::class, ActivityOptions::new()->withStartToCloseTimeout(10)->withRetryOptions(RetryOptions::new()->withMaximumAttempts(1)));\n}}\n\n#[WorkflowMethod]\npublic function run()\n{{\n{body}return [$k, $this->count];\n}}\n\n{handler}}}\n",
        work = work_of(data),
    )
}

fn program(class: &str, seed: u64, data: Data) -> Program {
    let mut generator = Generator {
        random: Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x51F1_0E5A_77C3_B00D),
        data,
        variables: vec![],
        counters: HashSet::new(),
        yields: 0,
        conditions: 0,
        next: 0,
        in_loop: false,
        in_switch: false,
        in_main: false,
    };
    let shape = SHAPES.get(usize::try_from(seed % PERIOD).unwrap()).filter(|_| data == Data::Unknown);
    let (shape, body, members) = match shape {
        Some((shape, build)) => {
            let (body, handler) = build(&mut generator);
            (*shape, format!("$k = 0;\n{body}"), format!("{MEMBERS}{handler}"))
        }
        None => {
            let (body, handler) = generator.statements();
            ("statements", body, handler)
        }
    };
    let messages = if members.contains("#[SignalMethod]") {
        json!({ "signals": { "note": [[1]] } })
    } else if members.contains("#[UpdateMethod]") {
        json!({ "updates": { "change": [[1]] } })
    } else {
        json!({})
    };
    Program { shape, source: workflow(class, data, &body, &members), messages }
}

fn handler(is_update: bool, body: &str) -> String {
    let (attribute, name) = if is_update { ("UpdateMethod", "change") } else { ("SignalMethod", "note") };
    format!("#[{attribute}]\npublic function {name}(int $n)\n{{\n{body}}}\n")
}

fn work_of(data: Data) -> &'static str {
    if data == Data::Known { "KnownWork" } else { "UnknownWork" }
}

fn work(data: Data) -> String {
    let number = if data == Data::Known { "int" } else { "float" };
    format!(
        "<?php\n\nnamespace Unknown;\n\nuse Temporal\\Activity\\ActivityInterface;\n\n#[ActivityInterface]\ninterface {}\n{{\n    public function measure(): {number};\n\n    public function load();\n\n    public function name();\n\n    public function items(): array;\n\n    public function risky(): void;\n\n    public function mark(string $place): void;\n}}\n",
        work_of(data)
    )
}

fn results(data: Data) -> [(String, [Value; VALUES]); 4] {
    let numbers = if data == Data::Known { [json!(0), json!(1), json!(2)] } else { [json!(0.5), json!(1.5), json!(2.5)] };
    [
        ("measure".into(), numbers),
        ("load".into(), [json!(null), json!(1), json!(2)]),
        ("items".into(), [json!([]), json!([1]), json!([1, 2])]),
        ("name".into(), [json!("a b"), json!("a  b"), json!("c")]),
    ]
}

impl Program {
    fn calls(&self, activity: &str) -> bool {
        self.source.contains(&format!("->{activity}("))
    }
}

impl Generator {
    fn statements(&mut self) -> (String, String) {
        let kind = self.random.below(3);
        let handler = if kind == 0 {
            String::new()
        } else {
            self.yields = HANDLER_YIELDS;
            self.conditions = HANDLER_CONDITIONS;
            self.start(&[("$n", Kind::Count)]);
            let body = self.fetched(Kind::Number) + &self.block(DEPTH - 1) + &self.stored();
            let answer = if kind == 2 { format!("return {};\n", self.choice_of_places()) } else { String::new() };
            handler(kind == 2, &(body + &answer))
        };
        self.yields = YIELDS;
        self.conditions = MAIN_CONDITIONS;
        self.in_main = true;
        self.start(&[("$k", Kind::Count)]);
        let first = [Kind::Number, Kind::Mixed, Kind::List, Kind::Time][self.random.below(if self.data == Data::Known { 3 } else { 4 })];
        let body = format!("$k = {};\n{}{}", self.random.below(3), self.fetched(first), self.block(DEPTH));
        (body, handler)
    }

    fn one_of(&mut self, texts: &[&str]) -> String {
        texts[self.random.below(texts.len())].into()
    }

    fn acted(&mut self) -> String {
        let place = self.place();
        match self.random.below(5) {
            0 | 1 => format!("return {place};\n"),
            2 => "$this->count = $this->count + 1;\n".into(),
            _ => format!("yield $this->work->mark({place});\n"),
        }
    }

    fn tested(&mut self, condition: &str) -> String {
        let otherwise = if self.random.chance(30) { format!(" else {{\n{}}}", self.acted()) } else { String::new() };
        format!("if ({condition}) {{\n{}}}{otherwise}\n", self.acted())
    }

    fn selected(&mut self, subject: &str, first: &str, second: &str) -> String {
        if self.random.chance(50) {
            return format!("switch ({subject}) {{\ncase {first}:\n{}break;\ncase {second}:\n{}}}\n", self.acted(), self.acted());
        }
        format!("yield $this->work->mark(match ({subject}) {{ {first} => {}, {second} => {}, default => {} }});\n", self.place(), self.place(), self.place())
    }

    fn texts(&mut self) -> (String, String) {
        let [first, second] = [["'a b'", "'a  b'"], ["'a  b'", "'a b'"], ["'a b'", "'c'"], ["'a   b'", "'a  b'"]][self.random.below(4)];
        let operator = self.one_of(&["===", "===", "==", "!=="]);
        let tests = match self.random.below(4) {
            0 => self.selected("$text", first, second),
            1 => self.tested(&format!("in_array($text, [{first}], true)")) + &self.tested(&format!("in_array($text, [{second}], true)")),
            _ => self.tested(&format!("$text {operator} {first}")) + &self.tested(&format!("$text {operator} {second}")),
        };
        (format!("$text = yield $this->work->name();\n{tests}"), String::new())
    }

    fn precedence(&mut self) -> (String, String) {
        let families = [
            ["$v ?? 0 == 1", "($v ?? 0) == 1", "$v ?? 0", "$v ?? (0 == 1)"],
            ["$v === 1 && $k > 0 || $v === 2", "$v === 1 && ($k > 0 || $v === 2)", "$v === 1 || $k > 0 && $v === 2", "($v === 1 || $k > 0) && $v === 2"],
            ["!$v === false", "!($v === false)", "!$v && $k === 0 || $v === 2", "!($v && $k === 0 || $v === 2)"],
            ["$v ?? $k == 0", "($v ?? $k) == 0", "$v === 2 || $v ?? 0 == 1", "($v === 2 || ($v ?? 0) == 1) && $k == 0"],
        ];
        let (first, second) = if self.random.chance(50) {
            let test = match self.random.below(3) {
                0 => format!("switch ($v ?? 0) {{\ncase 1:\n{}}}\n", self.acted()),
                1 => self.selected("$v ?? 0", "1", "2"),
                _ => self.tested("($v ?? 0) == 1"),
            };
            (test, "$v ?? 0 == 1".into())
        } else {
            let alike = families[self.random.below(families.len())];
            let test = self.one_of(&alike);
            (self.tested(&test), self.one_of(&alike))
        };
        (format!("$v = yield $this->work->load();\n{first}{}", self.tested(&second)), String::new())
    }

    fn changed(&mut self) -> (String, String) {
        let limit = self.threshold();
        let lower = "$this->level = $this->level - 1.0;\n";
        let object = self.random.chance(40);
        let (start, read) = if object {
            ("$order = new Order(yield $this->work->measure());\n$other = $order;\n", "$order->total")
        } else {
            ("$this->level = yield $this->work->measure();\n", "$this->level")
        };
        let test = self.one_of(&["READ > LIMIT", "READ <= LIMIT", "READ - 1.0 > LIMIT"]).replace("READ", read).replace("LIMIT", limit);
        let mut handler_text = String::new();
        let change = match (object, self.random.below(6)) {
            (_, 0) => String::new(),
            (true, 1) => "$order->discount();\n".into(),
            (true, 2) => "$other->discount();\n".into(),
            (true, 3) => "$other->total = $other->total - 1.0;\n".into(),
            (true, _) => "Workflow::async(function () use ($other) {\n$other->discount();\nyield $this->work->mark('scope');\n});\n".into(),
            (false, 1) => lower.into(),
            (false, 2) => "$this->lower();\n".into(),
            (false, 3) => format!("Workflow::async(function () {{\n{lower}yield $this->work->mark('scope');\n}});\n"),
            (false, form) => {
                handler_text = handler(form == 5, lower);
                format!("yield $this->work->mark({});\n", self.place())
            }
        };
        (format!("{start}{}{change}{}", self.tested(&test), self.tested(&test)), handler_text)
    }

    fn held(&mut self) -> (String, String) {
        let limit = self.threshold();
        let (keep, held, written) = [
            ("$list = [1.5, $order];\n", "$list[1]", "$order"),
            ("$list = ['a' => $order];\n", "$list['a']", "$order"),
            ("$cart = new Cart($order);\n$copy = clone $cart;\n", "$copy->order", "$cart->order"),
            ("$copy = clone $order;\n", "$copy", "$order"),
        ][self.random.below(4)];
        let read = if self.random.chance(75) { held } else { "$order" };
        let written = if self.random.chance(70) { "$order" } else { written };
        let test = format!("{read}->total > {limit}");
        let change = self.one_of(&["WRITTEN->discount();\n", "WRITTEN->total = WRITTEN->total - 1.0;\n"]).replace("WRITTEN", written);
        (format!("$order = new Order(yield $this->work->measure());\n{keep}{}{change}{}", self.tested(&test), self.tested(&test)), String::new())
    }

    fn awaited(&mut self) -> (String, String) {
        let limit = self.threshold();
        let state = self.one_of(&["load", "name", "measure"]);
        let mixed = self.one_of(&[
            "$this->state",
            "$this->state ?? 0",
            "($this->changed ? $this->state : $this->state)",
            "in_array($this->state, [1, 'c', 2.5], true)",
            "$this->isSet()",
        ]);
        let number = self
            .one_of(&[
                "$this->level",
                "$this->isAbove(LIMIT)",
                "($this->count === 0 ? $this->level > LIMIT : false)",
                "$this->level > LIMIT && $this->state === null",
            ])
            .replace("LIMIT", limit);
        let wait = |condition: &str, act: &str| {
            format!("$scope = Workflow::async(function () {{\nyield Workflow::await(fn () => {condition});\nif ($this->changed) {{\n{act}}}\n}});\n")
        };
        let act = format!("yield $this->work->mark({});\n", self.place());
        let end = "$this->changed = true;\n";
        match self.random.below(4) {
            0 => (format!("$this->state = yield $this->work->{state}();\n{}{end}yield $scope;\n", wait(&mixed, &act)), String::new()),
            1 => (format!("$state = yield $this->work->{state}();\n{}{end}$this->state = $state;\nyield $scope;\n", wait(&mixed, &act)), String::new()),
            2 => (format!("$level = yield $this->work->measure();\n{}{end}$this->level = $level;\nyield $scope;\n", wait(&number, &act)), String::new()),
            _ => {
                let is_update = self.random.chance(50);
                (
                    format!("yield Workflow::await(fn () => {number});\n{act}"),
                    handler(is_update, &format!("$this->level = yield $this->work->measure();\n{end}")),
                )
            }
        }
    }

    fn rounds(&mut self) -> (String, String) {
        let known = 1 + self.random.below(2);
        let last = known + 1 + self.random.below(2);
        let unknown = self.one_of(&["$v !== null", "$v === 1", "$v", "$v > 1"]);
        let test = match self.random.below(3) {
            0 => format!("$i < {last} && ($i < {known} || {unknown})"),
            1 => format!("$i < {known} || $i < {last} && {unknown}"),
            _ => format!("$i < {known} || {unknown} && $i < {last}"),
        };
        let round = known + self.random.below(last - known + 1);
        let act = format!("if ($i === {round}) {{\n{}}}\n", self.acted());
        let loop_ = match self.random.below(3) {
            0 => format!("$i = 0;\ndo {{\n$i = $i + 1;\n{act}}} while ({test});\n"),
            1 => format!("$i = 0;\nwhile ({test}) {{\n$i = $i + 1;\n{act}}}\n"),
            _ => format!("for ($i = 0; {test}; $i++) {{\n{act}}}\n"),
        };
        (format!("$v = yield $this->work->load();\n{loop_}{}", self.tested("$i > 2")), String::new())
    }

    fn computed(&mut self) -> (String, String) {
        let activity = self.one_of(&["measure", "load"]);
        let sum = self.one_of(&["$v + 1", "$v * 2", "-$v", "$v - $v", "($v ?? 1) + $k", "1 + $v * 2", "$v + 0.5"]);
        let [first, second] =
            [["$sum > 1", "$sum > 2"], ["$sum == 2", "$v == 2"], ["$v + 1 > 2", "$v > 1"], ["(bool) $sum", "$sum === 0"]][self.random.below(4)];
        let end = self.one_of(&["return $sum;\n", "return $v + 1;\n", "$k = $sum;\n"]);
        (format!("$v = yield $this->work->{activity}();\n$sum = {sum};\n{}{}{end}", self.tested(first), self.tested(second)), String::new())
    }

    fn start(&mut self, own: &[(&str, Kind)]) {
        self.variables = vec![("$this->level".into(), Kind::Number), ("$this->count".into(), Kind::Count)];
        self.variables.extend(own.iter().map(|(name, kind)| (name.to_string(), *kind)));
    }

    fn fresh(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("{prefix}{}", self.next)
    }

    fn variable(&mut self, kinds: &[Kind]) -> Option<(String, Kind)> {
        let found: Vec<_> = self.variables.iter().filter(|(_, kind)| kinds.contains(kind)).cloned().collect();
        (!found.is_empty()).then(|| found[self.random.below(found.len())].clone())
    }

    fn assignable(&mut self, kinds: &[Kind]) -> Option<(String, Kind)> {
        self.variable(kinds).filter(|(name, _)| !self.counters.contains(name))
    }

    fn threshold(&mut self) -> &'static str {
        match (self.data, self.random.below(2)) {
            (Data::Known, 0) => "0",
            (Data::Known, _) => "1",
            (Data::Unknown, 0) => "1.0",
            (Data::Unknown, _) => "2.0",
        }
    }

    fn one(&self) -> &'static str {
        if self.data == Data::Known { "1" } else { "1.0" }
    }

    fn equal(&self) -> &'static str {
        if self.data == Data::Known { "=== 2" } else { "== 2" }
    }

    fn atom(&mut self) -> String {
        let kinds = if self.random.chance(25) { &[Kind::Count][..] } else { &[Kind::Number, Kind::Mixed, Kind::List, Kind::Time] };
        let Some((name, kind)) = self.variable(kinds) else { return "$this->count > 0".into() };
        let choice = self.random.below(8);
        match kind {
            Kind::Number => match choice {
                0 => format!("(bool) {name}"),
                1 => format!("{name} - {} > {}", self.one(), self.threshold()),
                2 | 3 => format!("{name} <= {}", self.threshold()),
                _ => format!("{name} > {}", self.threshold()),
            },
            Kind::Mixed => ["=== null", "!== null", "=== 1", self.equal(), "!== 2"]
                .get(choice)
                .map_or_else(|| self.mixed(&name), |comparison| format!("{name} {comparison}")),
            Kind::List => [
                format!("{name} === []"),
                format!("{name} !== []"),
                format!("count({name}) > 1"),
                format!("isset({name}[0])"),
                format!("empty({name})"),
                format!("in_array(2, {name}, true)"),
                format!("({name}[1] ?? 0) === 2"),
                format!("(bool) {name}"),
            ][choice]
                .clone(),
            Kind::Time => format!("{name} {} 100", ["<", ">"][choice % 2]),
            Kind::Count => format!("{name} {} {}", ["<", ">", "===", "!=="][choice % 4], self.random.below(3)),
        }
    }

    fn mixed(&mut self, name: &str) -> String {
        [format!("isset({name})"), format!("({name} ?? 1) === 1"), format!("is_int({name})"), format!("(bool) {name}")][self.random.below(4)].clone()
    }

    fn condition(&mut self, depth: usize) -> String {
        if self.conditions == 0 {
            return format!("$this->count > {}", self.random.below(3));
        }
        if depth == 0 || self.random.chance(50) {
            self.conditions -= 1;
            return self.atom();
        }
        match self.random.below(6) {
            0 | 1 => format!("({} && {})", self.condition(depth - 1), self.condition(depth - 1)),
            2 | 3 => format!("({} || {})", self.condition(depth - 1), self.condition(depth - 1)),
            4 => format!("!({})", self.condition(depth - 1)),
            _ => format!("({} ? {} : {})", self.condition(depth - 1), self.condition(depth - 1), self.condition(depth - 1)),
        }
    }

    fn place(&mut self) -> String {
        format!("'{}'", self.fresh("p"))
    }

    fn choice_of_places(&mut self) -> String {
        let default = if self.random.chance(80) { format!(", default => {}", self.place()) } else { String::new() };
        match (self.random.below(4), self.variable(&[Kind::Mixed])) {
            (0, _) => format!("match (true) {{ {} => {}, {} => {}{default} }}", self.condition(1), self.place(), self.condition(1), self.place()),
            (1 | 2, Some((name, _))) => format!("match ({name}) {{ null => {}, 1, 3 => {}{default} }}", self.place(), self.place()),
            _ => format!("({} ? {} : {})", self.condition(1), self.place(), self.place()),
        }
    }

    fn mark(&mut self) -> String {
        let place = if self.random.chance(40) { self.choice_of_places() } else { self.place() };
        self.yielded(&format!("yield $this->work->mark({place});\n"))
    }

    fn yielded(&mut self, statement: &str) -> String {
        if self.yields == 0 {
            return "$this->count = $this->count + 1;\n".into();
        }
        self.yields -= 1;
        statement.into()
    }

    fn value(&mut self, kind: Kind) -> String {
        let activity = match kind {
            Kind::Number => "measure",
            Kind::Mixed => "load",
            Kind::List => "items",
            Kind::Time | Kind::Count => return format!("Workflow::now()->getTimestamp() {} 5", ["+", "-"][self.random.below(2)]),
        };
        format!("yield $this->work->{activity}()")
    }

    fn fetched(&mut self, kind: Kind) -> String {
        if kind != Kind::Time && self.yields == 0 {
            return self.mark();
        }
        self.yields -= usize::from(kind != Kind::Time);
        let known = if self.random.chance(40) { self.assignable(&[kind]) } else { None };
        let value = self.value(kind);
        match known {
            Some((name, _)) => format!("{name} = {value};\n"),
            None => {
                let name = self.fresh("$v");
                self.variables.push((name.clone(), kind));
                format!("{name} = {value};\n")
            }
        }
    }

    fn stored(&mut self) -> String {
        let (name, _) = self.variable(&[Kind::Number]).unwrap();
        format!("$this->level = {name};\n$this->count = $this->count + 1;\n")
    }

    fn assigned(&mut self) -> String {
        let Some((name, kind)) = self.assignable(&[Kind::Number, Kind::Mixed, Kind::List, Kind::Count]) else { return self.mark() };
        match kind {
            Kind::Number => format!("{name} = {name} - {};\n", self.one()),
            Kind::Mixed => format!("{name} = {};\n", ["null", "1", "$k ?? 2"][self.random.below(3)].replace("$k", &name)),
            Kind::List => format!("{name} = {};\n", ["[]", "[1]"][self.random.below(2)]),
            Kind::Time | Kind::Count => format!("{name} = {name} + 1;\n"),
        }
    }

    fn block(&mut self, depth: usize) -> String {
        let visible = self.variables.len();
        let statements = (0..1 + self.random.below(3)).map(|_| self.statement(depth)).collect();
        self.variables.truncate(visible);
        statements
    }

    fn statement(&mut self, depth: usize) -> String {
        if depth == 0 {
            return match self.random.below(4) {
                0 => self.assigned(),
                _ => self.mark(),
            };
        }
        match self.random.below(16) {
            0 | 1 => self.mark(),
            2 | 3 => {
                let otherwise = match self.random.below(3) {
                    0 => String::new(),
                    1 => format!(" else {{\n{}}}", self.block(depth - 1)),
                    _ => format!(" elseif ({}) {{\n{}}} else {{\n{}}}", self.condition(1), self.block(depth - 1), self.block(depth - 1)),
                };
                format!("if ({}) {{\n{}}}{otherwise}\n", self.condition(2), self.block(depth - 1))
            }
            4 => self.switch(depth),
            5..=7 => self.repeated(depth),
            8 | 9 => {
                let kind = [Kind::Number, Kind::Mixed, Kind::List, Kind::Time][self.random.below(if self.data == Data::Known { 3 } else { 4 })];
                self.fetched(kind)
            }
            10 | 11 => self.assigned(),
            12 => self.attempt(depth),
            13 if self.in_main => format!("yield Workflow::await(fn (): bool => {});\n", self.condition(1)),
            14 => self.left(),
            _ => {
                let name = self.fresh("$v");
                let value = self.condition(2);
                let mark = self.yielded(&format!("if ({name}) {{\nyield $this->work->mark('{}');\n}}\n", &name[1..]));
                format!("{name} = {value};\n{mark}")
            }
        }
    }

    fn switch(&mut self, depth: usize) -> String {
        let kinds = if self.data == Data::Known { &[Kind::Count][..] } else { &[Kind::Mixed] };
        let Some((name, _)) = self.variable(kinds) else { return self.mark() };
        let fall = if self.random.chance(30) { "" } else { "break;\n" };
        let outer = std::mem::replace(&mut self.in_switch, true);
        let default = if self.random.chance(60) { format!("default:\n{}", self.block(depth - 1)) } else { String::new() };
        let switch = format!("switch ({name}) {{\ncase 1:\n{}{fall}case 2:\n{}break;\n{default}}}\n", self.block(depth - 1), self.block(depth - 1));
        self.in_switch = outer;
        switch
    }

    fn repeated(&mut self, depth: usize) -> String {
        if std::mem::replace(&mut self.in_loop, true) {
            return self.mark();
        }
        let one = self.one();
        let kind = if self.random.chance(35) { Kind::List } else { Kind::Number };
        let (name, kind) = self.variable(&[kind]).unwrap_or_else(|| ("$this->level".into(), Kind::Number));
        let visible = self.variables.len();
        let counter = self.fresh("$w");
        self.counters.insert(counter.clone());
        let loop_ = match (kind, self.random.below(3)) {
            (Kind::List, _) => {
                self.variables.push((counter.clone(), Kind::Mixed));
                format!("foreach ({name} as {counter}) {{\n{}}}\n", self.block(depth - 1))
            }
            (_, 0) => format!("for ({counter} = 0; {counter} < {name} - {one}; {counter}++) {{\n{}}}\n", self.block(depth - 1)),
            (_, form) => {
                self.variables.push((counter.clone(), Kind::Number));
                let test = format!("{counter} > {}", self.threshold());
                let test = if self.random.chance(30) { format!("{test} && {}", self.condition(1)) } else { test };
                let body = format!("{counter} = {counter} - {one};\n{}", self.block(depth - 1));
                match form {
                    1 => format!("{counter} = {name};\nwhile ({test}) {{\n{body}}}\n"),
                    _ => format!("{counter} = {name};\ndo {{\n{body}}} while ({test});\n"),
                }
            }
        };
        self.variables.truncate(visible);
        self.in_loop = false;
        loop_
    }

    fn attempt(&mut self, depth: usize) -> String {
        let risky = match self.random.below(4) {
            0 | 1 => self.yielded("yield $this->work->risky();\n"),
            2 => format!("if ({}) {{\nthrow new \\RuntimeException('stop');\n}}\n", self.condition(1)),
            _ => {
                let name = self.fresh("$v");
                format!("{name} = {};\n", self.choice_of_places())
            }
        };
        format!("try {{\n{risky}{}}} catch (\\Throwable) {{\n{}}}\n", self.block(depth - 1), self.block(depth - 1))
    }

    fn left(&mut self) -> String {
        let leave = match (self.in_loop && !self.in_switch, self.random.below(3)) {
            (true, 0) => "break;".into(),
            (true, 1) => "continue;".into(),
            _ => format!("return {};", self.place()),
        };
        format!("if ({}) {{\n{leave}\n}}\n", self.condition(1))
    }
}

enum Class {
    Agree { runs: usize },
    Refused(String),
    Disagree(String),
}

struct Record {
    seed: u64,
    shape: &'static str,
    source: String,
    class: Class,
}

fn is_choice(entry: &Value) -> bool {
    [&entry["event"], &entry["command"]].into_iter().any(|name| name == "choice")
}

fn without_choices(entries: &[Value]) -> Vec<Value> {
    entries.iter().filter(|entry| !is_choice(entry)).cloned().collect()
}

fn has_choice(outcome: &Outcome) -> bool {
    outcome.trace.iter().flat_map(|step| [&step.events, &step.commands]).flat_map(|list| list.as_array().into_iter().flatten()).any(is_choice)
}

fn verdict(outcome: &Outcome) -> String {
    serde_json::to_value(outcome.verdict).unwrap().as_str().unwrap().into()
}

struct Walk<'a> {
    graph: &'a Graph,
    host: Host,
    world: &'a IndexMap<String, Vec<Value>>,
}

#[derive(Clone)]
struct Route<'a> {
    batches: Vec<Vec<Value>>,
    states: Vec<&'a str>,
}

impl<'a> Walk<'a> {
    fn concrete(&self, batch: &[Value]) -> Vec<Vec<Value>> {
        let events = without_choices(batch);
        let mut batches = vec![vec![]];
        for (raw, event) in events.iter().zip(plain_events(&events)) {
            let operation = self.host.state.operations.get(&event["id"].as_u64().unwrap_or_default());
            let values = operation.and_then(|operation| self.world.get(&operation.name)).filter(|_| event["event"] == "reply" && event["ok"] == true);
            let variants: Vec<Value> = match values {
                None => vec![event],
                Some(values) if raw["value"].to_string().contains("Opaque") => values.iter().map(|value| with_value(&event, value)).collect(),
                Some(values) => values.iter().filter(|value| **value == event["value"]).map(|_| event.clone()).collect(),
            };
            batches = batches.into_iter().flat_map(|batch| variants.iter().map(move |event| [batch.clone(), vec![event.clone()]].concat())).collect();
        }
        batches
    }

    fn next(&self, states: &[&'a str]) -> Vec<(Vec<Value>, Vec<&'a str>)> {
        let mut next: IndexMap<String, (Vec<Value>, Vec<&'a str>)> = IndexMap::new();
        for target in states.iter().flat_map(|state| self.graph.edges.get(*state).into_iter().flatten()) {
            for batch in self.concrete(&self.graph.states[target].batch) {
                next.entry(json!(batch).to_string()).or_insert_with(|| (batch, vec![])).1.push(target);
            }
        }
        next.into_values().collect()
    }

    fn sent(&self, id: &str) -> Value {
        let frames = self.graph.states[id].commands.iter();
        frames.map(|frame| without_choices(frame.as_array().unwrap()).iter().map(command).collect::<Value>()).collect()
    }

    fn matching(&self, frames: &Value, states: &[&'a str]) -> Vec<&'a str> {
        states.iter().copied().filter(|id| mask(frames.clone(), &self.sent(id)) == self.sent(id)).collect()
    }

    fn deliver(&mut self, route: &Route<'a>, batch: &[Value]) -> Result<Vec<&'a str>, String> {
        let frames = json!(self.host.deliver(batch).map_err(|error| error.to_string())?);
        let states = self.matching(&frames, &route.states);
        if states.is_empty() {
            let sent: IndexSet<String> = route.states.iter().map(|id| self.sent(id).to_string()).collect();
            let (batch, before) = (json!(batch), json!(route.batches));
            return Err(format!("PHP sends {frames} for {batch} after {before}, but the model sends {}", Vec::from_iter(sent).join(" or ")));
        }
        Ok(states)
    }

    fn runs(&mut self) -> Result<usize, String> {
        let mut runs = 0;
        let mut open = vec![(Route { batches: vec![], states: vec![] }, None)];
        while let Some((mut route, branch)) = open.pop().filter(|_| runs < RUNS) {
            self.host.restart().unwrap();
            for batch in &route.batches {
                self.host.deliver(batch).map_err(|error| error.to_string())?;
            }
            let mut next = branch.map_or_else(|| self.next(&[self.graph.initial.as_str()]), |branch| vec![branch]);
            while !next.is_empty() {
                let (batch, states) = next.remove(0);
                open.extend(next.into_iter().map(|branch| (route.clone(), Some(branch))));
                route.states = states;
                route.states = self.deliver(&route, &batch)?;
                route.batches.push(batch);
                next = self.next(&route.states);
            }
            runs += 1;
        }
        Ok(runs)
    }
}

fn with_value(event: &Value, value: &Value) -> Value {
    let mut event = event.clone();
    event["value"] = value.clone();
    event
}

fn conflict(model: &[Outcome], worlds: &[Vec<Outcome>]) -> Option<String> {
    let differs = |outcome: &Outcome, opposite: &str| {
        let found = worlds.iter().flatten().any(|other| other.check == outcome.check && verdict(other) == opposite);
        found.then(|| format!("{} is {} in the model and {opposite} in the run engine", outcome.check, verdict(outcome)))
    };

    model.iter().find_map(|outcome| match verdict(outcome).as_str() {
        "holds" => differs(outcome, "violated"),
        "violated" if has_choice(outcome) => Some(format!("{} is violated, and its trace has a choice", outcome.check)),
        "violated" => differs(outcome, "holds"),
        _ => None,
    })
}

struct Experiment<'a> {
    project: &'a Project,
    class: String,
    program: &'a Program,
    data: Data,
}

impl Experiment<'_> {
    fn results(&self, choose: impl Fn(&[Value]) -> Vec<Value>) -> IndexMap<String, Vec<Value>> {
        results(self.data).into_iter().filter(|(name, _)| self.program.calls(name)).map(|(name, values)| (name, choose(&values))).collect()
    }

    fn options(&self, results: &IndexMap<String, Vec<Value>>, standard: bool) -> ModelOptions {
        let mut settings = self.program.messages.clone();
        settings["maxMessages"] = json!(1);
        settings["failures"] = if self.program.calls("risky") { json!({ "risky": ["down"] }) } else { json!({}) };
        settings["results"] = json!(results);
        settings["standard"] = json!(standard);
        settings["seconds"] = json!(SECONDS);
        settings["memory"] = json!(MEGABYTES);
        options(settings)
    }

    fn explored(&self, results: &IndexMap<String, Vec<Value>>) -> Result<Exploration, Error> {
        explore(self.project, &self.class, &self.options(results, true), RUNS)
    }

    fn class(&self, directory: &Path) -> Result<Class, Error> {
        let world = self.results(<[Value]>::to_vec);
        let given = if self.data == Data::Known { world.clone() } else { IndexMap::new() };
        let model = Cases::convert(self.project, &self.class, &self.options(&given, true))?.check(directory)?;
        let is_unanswered = |outcome: &&Outcome| match verdict(outcome).as_str() {
            "undetermined" => !["StandardFinishes", "StandardNoPhpError"].contains(&outcome.check.as_str()),
            verdict => verdict == "error",
        };
        if let Some(outcome) = model.iter().find(is_unanswered) {
            return Ok(Class::Refused(format!("{}: {}", outcome.check, outcome.message.clone().unwrap_or_default())));
        }
        let options = self.options(&given, false);
        let graph = Specification::new(&Model::convert(self.project, &self.class, &options)?).graph();
        let host = Host::start(&self.project.directory, &self.class, options.arguments)?;
        let runs = match (Walk { graph: &graph, host, world: &world }).runs() {
            Ok(runs) => runs,
            Err(message) => return Ok(Class::Disagree(message)),
        };
        let run = self.explored(&world)?;
        if run.paths != runs {
            return Ok(Class::Disagree(format!("The run engine has {} runs, and {runs} of them are in the model", run.paths)));
        }
        let holds_in_a_run = self.data == Data::Unknown && model.iter().any(|outcome| verdict(outcome) == "violated");
        let mut worlds = vec![run.outcomes];
        for index in (0..VALUES).filter(|_| holds_in_a_run) {
            worlds.push(self.explored(&self.results(|values| vec![values[index].clone()]))?.outcomes);
        }
        Ok(conflict(&model, &worlds).map_or(Class::Agree { runs }, Class::Disagree))
    }
}

fn measured(directory: &Path, seed: u64, data: Data) -> Record {
    let class = format!("Program{seed}");
    let program = program(&class, seed, data);
    let class = classified(directory, &class, &program, data);
    Record { seed, shape: program.shape, source: program.source, class }
}

fn classified(directory: &Path, class: &str, program: &Program, data: Data) -> Class {
    std::fs::write(directory.join(format!("src/{class}.php")), &program.source).unwrap();
    let compared = std::panic::catch_unwind(|| {
        let project = Project::open(directory)?;
        Experiment { project: &project, class: format!("Unknown\\{class}"), program, data }.class(&directory.join(format!("{class}-model")))
    });
    match compared {
        Ok(Ok(class)) => class,
        Ok(Err(error)) => Class::Refused(error.to_string()),
        Err(panic) => Class::Disagree(panic.downcast_ref::<String>().cloned().unwrap_or_else(|| "panic".into())),
    }
}

fn unknown_project() -> PathBuf {
    let directory = twa::temp_directory("unknown").unwrap();
    std::fs::create_dir_all(directory.join("src")).unwrap();
    std::fs::create_dir_all(directory.join("vendor")).unwrap();
    std::os::unix::fs::symlink(project().join("vendor/composer"), directory.join("vendor/composer")).unwrap();
    let autoload = format!(
        "<?php\n\nrequire '{}';\nspl_autoload_register(function (string $class): void {{\n    $file = __DIR__ . '/../src/' . substr($class, strlen('Unknown\\\\')) . '.php';\n    if (str_starts_with($class, 'Unknown\\\\') && is_file($file)) {{\n        require $file;\n    }}\n}});\n",
        project().join("vendor/autoload.php").display()
    );
    std::fs::write(directory.join("vendor/autoload.php"), autoload).unwrap();
    std::fs::write(directory.join("src/Order.php"), ORDER).unwrap();
    std::fs::write(directory.join("src/Cart.php"), CART).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"Unknown\\": "src"}}}"#).unwrap();
    for data in [Data::Known, Data::Unknown] {
        std::fs::write(directory.join(format!("src/{}.php", work_of(data))), work(data)).unwrap();
    }
    directory
}

fn line(record: &Record) -> String {
    let (class, reason) = match &record.class {
        Class::Agree { runs } => ("AGREE", format!("{runs} runs")),
        Class::Refused(reason) => ("REFUSED", reason.clone()),
        Class::Disagree(reason) => ("DISAGREE", reason.clone()),
    };
    json!({ "class": class, "seed": record.seed, "shape": record.shape, "reason": reason, "source": record.source }).to_string()
}

fn check_generated_programs(data: Data, suite: Range<u64>) {
    let seeds = std::env::var(COUNT_VARIABLE).map_or(suite, |count| 0..count.parse().unwrap());
    let directory = unknown_project();
    let next = AtomicU64::new(seeds.start);
    let records = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                while let Some(seed) = Some(next.fetch_add(1, Ordering::Relaxed)).filter(|seed| *seed < seeds.end) {
                    let record = measured(&directory, seed, data);
                    records.lock().unwrap().push(record);
                }
            });
        }
    });
    std::fs::remove_dir_all(&directory).unwrap();
    let mut records = records.into_inner().unwrap();
    records.sort_by_key(|record| record.seed);
    for record in &records {
        println!("{}", line(record));
    }
    let of = |matches: fn(&Class) -> bool| -> Vec<String> { records.iter().filter(|record| matches(&record.class)).map(line).collect() };
    let [agreements, refusals, disagreements] = [
        of(|class| matches!(class, Class::Agree { .. })),
        of(|class| matches!(class, Class::Refused(reason) if !reason.contains(STOPPED_LOOP))),
        of(|class| matches!(class, Class::Disagree(_))),
    ];
    println!("agreements {}, refusals {}, disagreements {}", agreements.len(), refusals.len(), disagreements.len());

    assert_eq!(disagreements, Vec::<String>::new());
    assert_eq!(refusals, Vec::<String>::new());
}

#[test]
fn programs_with_known_data_have_the_runs_of_the_real_worker() {
    check_generated_programs(Data::Known, KNOWN_SEEDS);
}

#[test]
fn programs_with_unknown_data_have_the_runs_of_the_real_worker() {
    check_generated_programs(Data::Unknown, UNKNOWN_SEEDS);
}

fn check_an_await_after_a_change(class: &str, condition: &str) {
    let directory = unknown_project();
    let body = format!("$k = 0;\n$loaded = yield $this->work->load();\nyield Workflow::await(fn (): bool => {condition});\n");
    let handler = "#[UpdateMethod]\npublic function change(int $n)\n{\n$this->level = yield $this->work->measure();\nreturn 'p1';\n}\n";
    let program = Program { shape: "await", source: workflow(class, Data::Unknown, &body, handler), messages: json!({ "updates": { "change": [[1]] } }) };

    let class = classified(&directory, class, &program, Data::Unknown);
    std::fs::remove_dir_all(&directory).unwrap();

    let conflict = match class {
        Class::Agree { .. } => None,
        Class::Refused(reason) | Class::Disagree(reason) => Some(reason),
    };
    assert_eq!(conflict, None);
}

#[test]
fn an_await_sees_the_value_that_a_handler_changes_in_the_same_task() {
    check_an_await_after_a_change("Changed", "$this->level > 1.0");
}

#[test]
fn an_await_with_a_ternary_sees_the_value_that_a_handler_changes_in_the_same_task() {
    check_an_await_after_a_change("ChangedTernary", "($this->count < 0 ? $k < 1 : $this->level > 1.0)");
}
