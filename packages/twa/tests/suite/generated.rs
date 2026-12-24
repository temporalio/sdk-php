use crate::support::options;
use serde_json::{Value, json};
use std::ops::Range;
use std::path::Path;
use std::process::Command;
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use twa::{Cases, Error, Outcome, Project, Verdict};

const SUITE_SEEDS: Range<u64> = 0..200;
pub const COUNT_VARIABLE: &str = "TWA_GENERATED";
const WORKERS: usize = 4;
const CLASS: &str = "Generated\\Program";
const TEXTS: [&str; 9] = ["", "a", "ab", "Zed", "12", "3x", " 4 ", "0", "x y"];
const KEYS: [&str; 4] = ["a", "b", "k1", "1x"];
const MODEL_STOPS: [&str; 6] = [
    "The model does not ",
    "PHP can change the type of the array key.",
    "PHP 8.2 and PHP 8.3 give ",
    "The SDK gives an object ",
    "The value of the expression is outside the integer range of the model",
    "The rule Agrees compares a value that the model does not know",
];
const STOP: &str = " stops with an error: ";
const BOX: &str = r"<?php

namespace Generated;

final class Box
{
    public function __construct(public int $n = 0, public string $s = '', public ?int $m = null)
    {
    }

    public function get(): int
    {
        return $this->n + 1;
    }

    public function with(int $n): Box
    {
        return new Box($n, $this->s, $this->m);
    }
}
";
const SUIT: &str = "<?php\n\nnamespace Generated;\n\nenum Suit: string\n{\n    case Hearts = 'h';\n    case Spades = 's';\n}\n";
const LEVEL: &str = "<?php\n\nnamespace Generated;\n\nenum Level: int\n{\n    case Low = 1;\n    case High = 5;\n}\n";
const MODE: &str = "<?php\n\nnamespace Generated;\n\nenum Mode\n{\n    case On;\n    case Off;\n}\n";
const RUNNER: &str = r"<?php

set_error_handler(fn (): bool => true);
spl_autoload_register(function (string $class): void {
    $file = __DIR__ . '/src/' . substr($class, strlen('Generated\\')) . '.php';
    if (is_file($file)) {
        require $file;
    }
});
try {
    echo json_encode(['value' => (new Generated\Program())->run()], JSON_THROW_ON_ERROR);
} catch (Throwable $error) {
    echo json_encode(['error' => ['class' => $error::class, 'message' => $error->getMessage()]]);
}
";

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Int,
    Text,
    Bool,
    Null,
    MaybeInt,
    Ints,
    Texts,
    Map,
    Box,
    MaybeBox,
}

impl Kind {
    fn hint(self) -> &'static str {
        match self {
            Kind::Int => "int",
            Kind::Text => "string",
            Kind::Bool => "bool",
            Kind::Null => "null",
            Kind::MaybeInt => "?int",
            Kind::Ints | Kind::Texts | Kind::Map => "array",
            Kind::Box => "Box",
            Kind::MaybeBox => "?Box",
        }
    }
}

pub struct Random(pub u64);

impl Random {
    pub fn below(&mut self, bound: usize) -> usize {
        self.0 = self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize % bound
    }

    pub fn chance(&mut self, percent: usize) -> bool {
        self.below(100) < percent
    }
}

#[derive(Default)]
struct Scope {
    locals: Vec<(String, Kind)>,
    statements: Vec<String>,
    this: bool,
    block: bool,
}

struct Parameter {
    name: String,
    kind: Kind,
    default: Option<String>,
    variadic: bool,
}

struct Generator {
    random: Random,
    scope: Scope,
    members: Vec<String>,
    next: usize,
}

fn program(seed: u64) -> String {
    let mut generator = Generator {
        random: Random(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03),
        scope: Scope { this: true, block: true, ..Scope::default() },
        members: vec![],
        next: 0,
    };
    let strict = if generator.random.chance(70) { "\ndeclare(strict_types=1);\n" } else { "" };
    let count = 2 + generator.random.below(3);
    let items: Vec<String> = (0..count)
        .map(|_| {
            let kind = generator.top();
            generator.expression(kind, 3)
        })
        .collect();
    let statements: String = generator.scope.statements.iter().map(|statement| format!("        {statement}\n")).collect();
    let members: String = generator.members.iter().map(|member| format!("\n{member}")).collect();

    format!(
        "<?php\n{strict}\nnamespace Generated;\n\nuse Temporal\\Workflow\\WorkflowInterface;\nuse Temporal\\Workflow\\WorkflowMethod;\n\n#[WorkflowInterface]\nfinal class Program\n{{\n    #[WorkflowMethod]\n    public function run()\n    {{\n{statements}        return [{}];\n    }}\n{members}}}\n",
        items.join(", ")
    )
}

impl Generator {
    fn top(&mut self) -> Kind {
        [
            Kind::Int,
            Kind::Int,
            Kind::Int,
            Kind::Text,
            Kind::Text,
            Kind::Text,
            Kind::Bool,
            Kind::Bool,
            Kind::MaybeInt,
            Kind::Ints,
            Kind::Ints,
            Kind::Texts,
            Kind::Map,
            Kind::Box,
        ][self.random.below(14)]
    }

    fn fresh(&mut self, prefix: &str) -> String {
        self.next += 1;
        format!("{prefix}{}", self.next)
    }

    fn local(&mut self, kind: Kind) -> Option<String> {
        let names: Vec<String> = self.scope.locals.iter().filter(|(_, local)| *local == kind).map(|(name, _)| name.clone()).collect();
        if names.is_empty() {
            return None;
        }
        Some(names[self.random.below(names.len())].clone())
    }

    fn define(&mut self, kind: Kind, value: String) -> String {
        let name = self.fresh("$v");
        self.scope.statements.push(format!("{name} = {value};"));
        self.scope.locals.push((name.clone(), kind));
        name
    }

    fn inside(&mut self, scope: Scope, kind: Kind, depth: usize) -> (Vec<String>, String) {
        let outer = std::mem::replace(&mut self.scope, scope);
        let value = self.expression(kind, depth);
        let inner = std::mem::replace(&mut self.scope, outer);
        (inner.statements, value)
    }

    fn number(&mut self) -> String {
        (self.random.below(16) as i64 - 3).to_string()
    }

    fn text(&mut self) -> String {
        format!("'{}'", TEXTS[self.random.below(TEXTS.len())])
    }

    fn literal(&mut self, kind: Kind) -> String {
        match kind {
            Kind::Int => self.number(),
            Kind::Text => self.text(),
            Kind::Bool => ["true", "false"][self.random.below(2)].into(),
            Kind::Null => "null".into(),
            Kind::MaybeInt if self.random.chance(50) => "null".into(),
            Kind::MaybeInt => self.number(),
            Kind::Ints => format!("[{}]", (0..self.random.below(4)).map(|_| self.number()).collect::<Vec<_>>().join(", ")),
            Kind::Texts => format!("[{}]", (0..self.random.below(4)).map(|_| self.text()).collect::<Vec<_>>().join(", ")),
            Kind::Map => {
                let start = self.random.below(KEYS.len());
                let entries: Vec<String> =
                    (0..self.random.below(KEYS.len() + 1)).map(|index| format!("'{}' => {}", KEYS[(start + index) % KEYS.len()], self.number())).collect();
                format!("[{}]", entries.join(", "))
            }
            Kind::Box => format!("(new Box({}, {}))", self.number(), self.text()),
            Kind::MaybeBox if self.random.chance(50) => "null".into(),
            Kind::MaybeBox => self.literal(Kind::Box),
        }
    }

    fn leaf(&mut self, kind: Kind) -> String {
        if self.random.chance(50)
            && let Some(name) = self.local(kind)
        {
            return name;
        }
        self.literal(kind)
    }

    fn expression(&mut self, kind: Kind, depth: usize) -> String {
        if depth == 0 || self.random.chance(20) {
            return self.leaf(kind);
        }
        let depth = depth - 1;
        match kind {
            Kind::Int => self.integer(depth),
            Kind::Text => self.string(depth),
            Kind::Bool => self.boolean(depth),
            Kind::Null => "null".into(),
            Kind::MaybeInt => self.maybe_integer(depth),
            Kind::Ints => self.integers(depth),
            Kind::Texts => self.strings(depth),
            Kind::Map => self.map(depth),
            Kind::Box => self.object(depth),
            Kind::MaybeBox => self.maybe_object(depth),
        }
    }

    fn integer(&mut self, depth: usize) -> String {
        match self.random.below(19) {
            0..=2 => {
                let operator = ["+", "-", "*"][self.random.below(3)];
                format!("({} {operator} {})", self.expression(Kind::Int, depth), self.expression(Kind::Int, depth))
            }
            3 => format!("intdiv({}, {})", self.expression(Kind::Int, depth), self.expression(Kind::Int, depth)),
            4 => match self.random.below(3) {
                0 => format!("abs({})", self.expression(Kind::Int, depth)),
                1 => format!("min({}, {})", self.expression(Kind::Int, depth), self.expression(Kind::Int, depth)),
                _ => format!("max({}, {})", self.expression(Kind::Int, depth), self.expression(Kind::Int, depth)),
            },
            5 => {
                let kind = [Kind::Ints, Kind::Texts, Kind::Map][self.random.below(3)];
                format!("count({})", self.expression(kind, depth))
            }
            6 => format!("strlen({})", self.expression(Kind::Text, depth)),
            7 => format!("array_sum({})", self.expression(Kind::Ints, depth)),
            8 => self.ternary(Kind::Int, depth),
            9 => format!("({} ?? {})", self.expression(Kind::MaybeInt, depth), self.expression(Kind::Int, depth)),
            10 => self.matched(Kind::Int, depth),
            11 => format!("{}->n", self.expression(Kind::Box, depth)),
            12 => format!("{}->get()", self.expression(Kind::Box, depth)),
            13 => ["Level::Low->value", "Level::High->value"][self.random.below(2)].into(),
            14 if self.random.chance(40) => format!("{}[{}]", self.expression(Kind::Ints, depth), self.random.below(4)),
            14 => format!("({}[{}] ?? {})", self.expression(Kind::Ints, depth), self.random.below(4), self.expression(Kind::Int, depth)),
            15 => self.attempt(Kind::Int, depth),
            16 => self.enumerated(Kind::Int, depth),
            17 => format!("-({})", self.expression(Kind::Int, depth)),
            _ => self.call(Kind::Int, depth),
        }
    }

    fn string(&mut self, depth: usize) -> String {
        match self.random.below(16) {
            0..=1 => format!("({} . {})", self.expression(Kind::Text, depth), self.expression(Kind::Text, depth)),
            2 => self.interpolated(depth),
            3 => {
                let function = ["strtoupper", "strtolower", "trim"][self.random.below(3)];
                format!("{function}({})", self.expression(Kind::Text, depth))
            }
            4 => {
                let kind = [Kind::Ints, Kind::Texts][self.random.below(2)];
                format!("implode('{}', {})", [",", "", "-"][self.random.below(3)], self.expression(kind, depth))
            }
            5 if self.random.chance(10) => format!("sprintf('%s %s', {})", self.expression(Kind::Text, depth)),
            5 => format!("sprintf('%s-%d', {}, {})", self.expression(Kind::Text, depth), self.expression(Kind::Int, depth)),
            6 => {
                let kind = [Kind::Int, Kind::Bool][self.random.below(2)];
                format!("(string) {}", self.expression(kind, depth))
            }
            7 => self.ternary(Kind::Text, depth),
            8 => self.matched(Kind::Text, depth),
            9 => format!("{}->s", self.expression(Kind::Box, depth)),
            10 => ["Suit::Hearts->value", "Suit::Spades->name", "Mode::On->name", "Level::High->name"][self.random.below(4)].into(),
            11 => self.attempt(Kind::Text, depth),
            12 if self.random.chance(40) => format!("{}[{}]", self.expression(Kind::Texts, depth), self.random.below(3)),
            12 => format!("({}[{}] ?? {})", self.expression(Kind::Texts, depth), self.random.below(3), self.expression(Kind::Text, depth)),
            13 => self.enumerated(Kind::Text, depth),
            _ => self.call(Kind::Text, depth),
        }
    }

    fn boolean(&mut self, depth: usize) -> String {
        match self.random.below(13) {
            0..=1 => {
                let operator = ["<", "<=", ">", ">=", "==", "!=", "===", "!=="][self.random.below(8)];
                format!("({} {operator} {})", self.expression(Kind::Int, depth), self.expression(Kind::Int, depth))
            }
            2 => {
                let scalars = [Kind::Int, Kind::Text, Kind::Bool, Kind::Null];
                let (left, right) = (scalars[self.random.below(4)], scalars[self.random.below(4)]);
                let operator = ["==", "!=", "==="][self.random.below(3)];
                format!("({} {operator} {})", self.expression(left, depth), self.expression(right, depth))
            }
            3 => match self.random.below(3) {
                0 => format!("!{}", self.expression(Kind::Bool, depth)),
                1 => format!("({} && {})", self.expression(Kind::Bool, depth), self.expression(Kind::Bool, depth)),
                _ => format!("({} || {})", self.expression(Kind::Bool, depth), self.expression(Kind::Bool, depth)),
            },
            4 if self.random.chance(50) => format!("in_array({}, {}, true)", self.expression(Kind::Int, depth), self.expression(Kind::Ints, depth)),
            4 => format!("in_array({}, {}, true)", self.expression(Kind::Text, depth), self.expression(Kind::Texts, depth)),
            5 => format!("array_key_exists('{}', {})", KEYS[self.random.below(KEYS.len())], self.expression(Kind::Map, depth)),
            6 => {
                let function = ["str_contains", "str_starts_with"][self.random.below(2)];
                format!("{function}({}, {})", self.expression(Kind::Text, depth), self.expression(Kind::Text, depth))
            }
            7 => {
                let function = ["is_int", "is_string", "is_bool", "is_array", "is_null"][self.random.below(5)];
                let kind = [Kind::Int, Kind::Text, Kind::Bool, Kind::MaybeInt, Kind::Ints][self.random.below(5)];
                format!("{function}({})", self.expression(kind, depth))
            }
            8 => {
                let kind = [Kind::Int, Kind::Text, Kind::Ints, Kind::MaybeInt][self.random.below(4)];
                format!("(bool) {}", self.expression(kind, depth))
            }
            9 => ["(Suit::Hearts === Suit::Spades)", "(Mode::On === Mode::On)", "(Mode::On !== Mode::Off)"][self.random.below(3)].into(),
            10 => match self.optional_object(depth) {
                Some(name) => format!("({name} instanceof Box)"),
                None => self.leaf(Kind::Bool),
            },
            11 => self.ternary(Kind::Bool, depth),
            _ => self.call(Kind::Bool, depth),
        }
    }

    fn maybe_integer(&mut self, depth: usize) -> String {
        match self.random.below(8) {
            0 => match self.optional_object(depth) {
                Some(name) => format!("{name}?->n"),
                None => self.leaf(Kind::MaybeInt),
            },
            1 => match self.optional_object(depth) {
                Some(name) => format!("{name}?->get()"),
                None => self.leaf(Kind::MaybeInt),
            },
            2 => format!("{}->m", self.expression(Kind::Box, depth)),
            3 if self.scope.block => {
                let list = match self.local(Kind::Ints) {
                    Some(name) => name,
                    None => {
                        let value = self.expression(Kind::Ints, depth);
                        self.define(Kind::Ints, value)
                    }
                };
                let function = ["array_pop", "array_shift"][self.random.below(2)];
                self.define(Kind::MaybeInt, format!("{function}({list})"))
            }
            4 => format!("{}[{}]", self.expression(Kind::Ints, depth), self.random.below(4)),
            5 => format!("({} ? {} : null)", self.expression(Kind::Bool, depth), self.expression(Kind::Int, depth)),
            _ => self.call(Kind::MaybeInt, depth),
        }
    }

    fn integers(&mut self, depth: usize) -> String {
        match self.random.below(11) {
            0 => format!("[{}]", (0..1 + self.random.below(3)).map(|_| self.expression(Kind::Int, depth)).collect::<Vec<_>>().join(", ")),
            1 => format!("range({}, {})", self.random.below(8) as i64 - 2, self.random.below(8) as i64 - 2),
            2 if self.random.chance(30) => format!("array_values(array_unique({}))", self.expression(Kind::Ints, depth)),
            2 => format!("array_values({})", self.expression(Kind::Map, depth)),
            3 if self.random.chance(50) => format!("array_slice({}, {})", self.expression(Kind::Ints, depth), self.random.below(7) as i64 - 3),
            3 => format!("array_slice({}, {}, {})", self.expression(Kind::Ints, depth), self.random.below(7) as i64 - 3, self.random.below(7) as i64 - 3),
            4 => format!("array_merge({}, {})", self.expression(Kind::Ints, depth), self.expression(Kind::Ints, depth)),
            5 => format!("[...{}, ...{}]", self.literal(Kind::Ints), self.literal(Kind::Ints)),
            6 => {
                let parameter = self.fresh("$p");
                let mut locals = self.scope.locals.clone();
                locals.push((parameter.clone(), Kind::Int));
                let list = self.expression(Kind::Ints, depth);
                let (_, test) = self.inside(Scope { locals, statements: vec![], this: self.scope.this, block: false }, Kind::Bool, depth.min(1));
                format!("array_filter({list}, fn (int {parameter}): bool => {test})")
            }
            7 => format!("array_filter({})", self.expression(Kind::Ints, depth)),
            8 => format!("array_keys({})", self.expression(Kind::Ints, depth)),
            9 => self.ternary(Kind::Ints, depth),
            _ => self.call(Kind::Ints, depth),
        }
    }

    fn strings(&mut self, depth: usize) -> String {
        match self.random.below(4) {
            0 => format!("[{}]", (0..1 + self.random.below(3)).map(|_| self.expression(Kind::Text, depth)).collect::<Vec<_>>().join(", ")),
            1 => format!("array_keys({})", self.expression(Kind::Map, depth)),
            2 => self.ternary(Kind::Texts, depth),
            _ => self.call(Kind::Texts, depth),
        }
    }

    fn map(&mut self, depth: usize) -> String {
        match self.random.below(5) {
            0 => {
                let start = self.random.below(KEYS.len());
                let entries: Vec<String> = (0..1 + self.random.below(KEYS.len()))
                    .map(|index| format!("'{}' => {}", KEYS[(start + index) % KEYS.len()], self.expression(Kind::Int, depth)))
                    .collect();
                format!("[{}]", entries.join(", "))
            }
            1 => format!("array_fill_keys({}, {})", self.expression(Kind::Texts, depth), self.expression(Kind::Int, depth)),
            2 => format!("array_merge({}, {})", self.expression(Kind::Map, depth), self.expression(Kind::Map, depth)),
            3 => self.ternary(Kind::Map, depth),
            _ => self.call(Kind::Map, depth),
        }
    }

    fn object(&mut self, depth: usize) -> String {
        match self.random.below(6) {
            0 => format!("(new Box({}, {}))", self.expression(Kind::Int, depth), self.expression(Kind::Text, depth)),
            1 => format!("(new Box(s: {}, n: {}))", self.expression(Kind::Text, depth), self.expression(Kind::Int, depth)),
            2 => format!("{}->with({})", self.expression(Kind::Box, depth), self.expression(Kind::Int, depth)),
            3 if self.scope.block => {
                let target = match self.local(Kind::Box) {
                    Some(name) => name,
                    None => {
                        let value = self.expression(Kind::Box, depth);
                        self.define(Kind::Box, value)
                    }
                };
                let kind = if self.random.chance(20) { Kind::MaybeInt } else { Kind::Int };
                let value = self.expression(kind, depth);
                self.scope.statements.push(format!("{target}->n = {value};"));
                target
            }
            4 => "(new Box())".into(),
            _ => self.call(Kind::Box, depth),
        }
    }

    fn maybe_object(&mut self, depth: usize) -> String {
        match self.random.below(3) {
            0 => format!("({} ? {} : null)", self.expression(Kind::Bool, depth), self.expression(Kind::Box, depth)),
            1 => self.expression(Kind::Box, depth),
            _ => "null".into(),
        }
    }

    fn optional_object(&mut self, depth: usize) -> Option<String> {
        if let Some(name) = self.local(Kind::MaybeBox) {
            return Some(name);
        }
        if !self.scope.block {
            return None;
        }
        let value = self.maybe_object(depth);
        Some(self.define(Kind::MaybeBox, value))
    }

    fn ternary(&mut self, kind: Kind, depth: usize) -> String {
        format!("({} ? {} : {})", self.expression(Kind::Bool, depth), self.expression(kind, depth), self.expression(kind, depth))
    }

    fn matched(&mut self, kind: Kind, depth: usize) -> String {
        if self.random.chance(25) {
            return format!(
                "match (true) {{ {} => {}, default => {} }}",
                self.expression(Kind::Bool, depth),
                self.expression(kind, depth),
                self.expression(kind, depth)
            );
        }
        let subject = self.expression(Kind::Int, depth);
        let arms = format!("1 => {}, 2, 3 => {}", self.expression(kind, depth), self.expression(kind, depth));
        let default = if self.random.chance(70) { format!(", default => {}", self.expression(kind, depth)) } else { String::new() };
        format!("match ({subject}) {{ {arms}{default} }}")
    }

    fn interpolated(&mut self, depth: usize) -> String {
        let kind = [Kind::Int, Kind::Text][self.random.below(2)];
        let name = match self.local(kind) {
            Some(name) => name,
            None if self.scope.block => {
                let value = self.expression(kind, depth);
                self.define(kind, value)
            }
            None => return format!("({} . {})", self.expression(Kind::Text, depth), self.expression(Kind::Text, depth)),
        };
        format!("\"<{{{name}}}>\"")
    }

    fn enumerated(&mut self, kind: Kind, depth: usize) -> String {
        if !self.scope.block {
            return self.ternary(kind, depth);
        }
        let test = self.expression(Kind::Bool, depth);
        let name = self.fresh("$v");
        self.scope.statements.push(format!("{name} = {test} ? Mode::On : Mode::Off;"));
        format!("match ({name}) {{ Mode::On => {}, Mode::Off => {} }}", self.expression(kind, depth), self.expression(kind, depth))
    }

    fn attempt(&mut self, kind: Kind, depth: usize) -> String {
        if !self.scope.block {
            return self.ternary(kind, depth);
        }
        let divisor = self.random.below(3);
        let risky = match self.random.below(3) {
            0 => format!("intdiv({}, {divisor})", self.expression(Kind::Int, depth)),
            1 => format!("match ({}) {{ 1 => {} }}", self.expression(Kind::Int, depth), self.expression(Kind::Int, depth)),
            _ => format!("strlen(sprintf('%s %s', {}))", self.expression(Kind::Text, depth)),
        };
        let risky = if kind == Kind::Text { format!("(string) {risky}") } else { risky };
        let fallback = if kind == Kind::Text { "$e->getMessage()".to_string() } else { "strlen($e->getMessage())".to_string() };
        let name = self.fresh("$v");
        let caught = match self.random.below(3) {
            0 => format!("catch (\\Error $e) {{ {name} = {fallback}; }}"),
            1 => format!("catch (\\TypeError $e) {{ {name} = {fallback}; }}"),
            _ => format!("catch (\\TypeError $e) {{ {name} = {}; }} catch (\\Error $e) {{ {name} = {fallback}; }}", self.literal(kind)),
        };
        self.scope.statements.push(format!("try {{ {name} = {risky}; }} {caught}"));
        self.scope.locals.push((name.clone(), kind));
        name
    }

    fn call(&mut self, kind: Kind, depth: usize) -> String {
        match self.random.below(6) {
            0 | 1 if self.scope.this => self.method(kind, depth, false),
            2 if self.scope.block => self.closure(kind, depth),
            3 if self.scope.block => self.arrow(kind, depth),
            4 => self.immediate(kind, depth),
            _ => self.method(kind, depth, true),
        }
    }

    fn method(&mut self, kind: Kind, depth: usize, is_static: bool) -> String {
        let name = self.fresh(if is_static { "s" } else { "m" });
        let parameters = self.parameters();
        let locals = parameters
            .iter()
            .map(|parameter| {
                let kind = match (parameter.variadic, parameter.kind) {
                    (true, Kind::Text) => Kind::Texts,
                    (true, _) => Kind::Ints,
                    (false, kind) => kind,
                };
                (parameter.name.clone(), kind)
            })
            .collect();
        let (statements, value) = self.inside(Scope { locals, statements: vec![], this: !is_static, block: true }, kind, depth.min(2));
        let returns = if self.random.chance(80) { format!(": {}", kind.hint()) } else { String::new() };
        let declarations: Vec<String> = parameters
            .iter()
            .map(|parameter| match (&parameter.default, parameter.variadic) {
                (_, true) => format!("{} ...{}", parameter.kind.hint(), parameter.name),
                (Some(default), false) => format!("{} {} = {default}", parameter.kind.hint(), parameter.name),
                (None, false) => format!("{} {}", parameter.kind.hint(), parameter.name),
            })
            .collect();
        let body: String = statements.iter().map(|statement| format!("        {statement}\n")).collect();
        let modifier = if is_static { "static " } else { "" };
        self.members
            .push(format!("    private {modifier}function {name}({}){returns}\n    {{\n{body}        return {value};\n    }}\n", declarations.join(", ")));
        let arguments = self.arguments(&parameters, depth);
        match is_static {
            true => format!("self::{name}({arguments})"),
            false => format!("$this->{name}({arguments})"),
        }
    }

    fn parameters(&mut self) -> Vec<Parameter> {
        let count = 1 + self.random.below(3);
        let mut parameters: Vec<Parameter> = vec![];
        for index in 0..count {
            let name = self.fresh("$p");
            let kind = [Kind::Int, Kind::Text, Kind::Bool, Kind::Ints, Kind::MaybeInt][self.random.below(5)];
            let variadic = index + 1 == count && matches!(kind, Kind::Int | Kind::Text) && self.random.chance(25);
            let optional = !variadic && (self.random.chance(35) || parameters.last().is_some_and(|last| last.default.is_some()));
            let default = match (optional, kind) {
                (false, _) => None,
                (true, Kind::MaybeInt) => Some("null".to_string()),
                (true, kind) => Some(self.literal(kind)),
            };
            parameters.push(Parameter { name, kind, default, variadic });
        }
        parameters
    }

    fn argument(&mut self, kind: Kind, depth: usize) -> String {
        if self.random.chance(3) {
            let other = [Kind::Int, Kind::Text, Kind::Bool, Kind::Null][self.random.below(4)];
            return self.expression(other, depth);
        }
        self.expression(kind, depth)
    }

    fn arguments(&mut self, parameters: &[Parameter], depth: usize) -> String {
        let variadic = parameters.iter().any(|parameter| parameter.variadic);
        let named = !variadic && self.random.chance(35);
        let mut given = vec![];
        let mut index = 0;
        while index < parameters.len()
            && !parameters[index].variadic
            && !(parameters[index].default.is_some() && self.random.chance(40))
            && !(named && self.random.chance(30))
        {
            given.push(self.argument(parameters[index].kind, depth));
            index += 1;
        }
        if index < parameters.len() && parameters[index].variadic {
            for _ in 0..self.random.below(3) {
                given.push(self.argument(parameters[index].kind, depth));
            }
            return given.join(", ");
        }
        if !named {
            return given.join(", ");
        }
        let mut names = vec![];
        for parameter in &parameters[index..] {
            if parameter.default.is_none() || self.random.chance(50) {
                let value = self.argument(parameter.kind, depth);
                names.push(format!("{}: {value}", &parameter.name[1..]));
            }
        }
        if self.random.chance(5) {
            names.push(match index {
                0 => "zz: 1".to_string(),
                _ => format!("{}: {}", &parameters[0].name[1..], self.literal(parameters[0].kind)),
            });
        }
        for position in (1..names.len()).rev() {
            names.swap(position, self.random.below(position + 1));
        }
        given.extend(names);
        given.join(", ")
    }

    fn closure(&mut self, kind: Kind, depth: usize) -> String {
        let parameter = self.fresh("$p");
        let input = [Kind::Int, Kind::Text][self.random.below(2)];
        let captured: Vec<(String, Kind)> = self.scope.locals.clone().into_iter().filter(|_| self.random.chance(50)).collect();
        let mut locals = captured.clone();
        locals.push((parameter.clone(), input));
        let (statements, value) = self.inside(Scope { locals, statements: vec![], this: self.scope.this, block: true }, kind, depth.min(2));
        let uses = match captured.is_empty() {
            true => String::new(),
            false => format!(" use ({})", captured.iter().map(|(name, _)| name.as_str()).collect::<Vec<_>>().join(", ")),
        };
        let body: String = statements.iter().map(|statement| format!("{statement} ")).collect();
        let name = self.fresh("$f");
        self.scope.statements.push(format!("{name} = function ({} {parameter}){uses}: {} {{ {body}return {value}; }};", input.hint(), kind.hint()));
        self.reassign(&captured);
        let argument = self.expression(input, depth);
        if self.scope.this && self.random.chance(30) {
            let apply = self.fresh("apply");
            self.members.push(format!(
                "    private function {apply}(\\Closure $f, {} $v): {}\n    {{\n        return $f($v);\n    }}\n",
                input.hint(),
                kind.hint()
            ));
            return format!("$this->{apply}({name}, {argument})");
        }
        format!("{name}({argument})")
    }

    fn arrow(&mut self, kind: Kind, depth: usize) -> String {
        let parameter = self.fresh("$p");
        let input = [Kind::Int, Kind::Text][self.random.below(2)];
        let mut locals = self.scope.locals.clone();
        locals.push((parameter.clone(), input));
        let (_, value) = self.inside(Scope { locals, statements: vec![], this: self.scope.this, block: false }, kind, depth.min(2));
        let name = self.fresh("$f");
        self.scope.statements.push(format!("{name} = fn ({} {parameter}): {} => {value};", input.hint(), kind.hint()));
        let visible = self.scope.locals.clone();
        self.reassign(&visible);
        let argument = self.expression(input, depth);
        format!("{name}({argument})")
    }

    fn immediate(&mut self, kind: Kind, depth: usize) -> String {
        let parameter = self.fresh("$p");
        let input = [Kind::Int, Kind::Text][self.random.below(2)];
        let mut locals = self.scope.locals.clone();
        locals.push((parameter.clone(), input));
        let (_, value) = self.inside(Scope { locals, statements: vec![], this: self.scope.this, block: false }, kind, depth.min(2));
        let argument = self.expression(input, depth);
        format!("(fn ({} {parameter}): {} => {value})({argument})", input.hint(), kind.hint())
    }

    fn reassign(&mut self, candidates: &[(String, Kind)]) {
        if candidates.is_empty() || !self.random.chance(40) {
            return;
        }
        let (name, kind) = candidates[self.random.below(candidates.len())].clone();
        let value = self.literal(kind);
        self.scope.statements.push(format!("{name} = {value};"));
    }
}

#[derive(Clone, Debug, PartialEq)]
enum Answer {
    Value(Value),
    Error(String, String),
    Compile(String),
    Endless,
}

enum Class {
    Agree,
    Refused(String),
    Disagree(Answer),
    CheckerError(String),
}

struct Record {
    seed: u64,
    source: String,
    php: Answer,
    class: Class,
}

fn php_answer(directory: &Path) -> Answer {
    let output = Command::new("php").args(["-d", "display_errors=stderr", "-d", "log_errors=0"]).arg(directory.join("runner.php")).output().unwrap();
    let Ok(answer) = serde_json::from_slice::<Value>(&output.stdout) else {
        return Answer::Compile(String::from_utf8_lossy(&output.stderr).trim().to_string());
    };
    match answer.get("error") {
        Some(error) => Answer::Error(error["class"].as_str().unwrap().into(), error["message"].as_str().unwrap().into()),
        None => Answer::Value(answer["value"].clone()),
    }
}

fn agreement(php: &Answer) -> Value {
    match php {
        Answer::Value(value) => json!({ "always": { "and": [
            { "not": { "status": "stuck" } },
            { "implies": ["finished", { "equals": [{ "result": [] }, { "value": value }] }] }
        ] } }),
        _ => json!({ "never": { "status": "completed" } }),
    }
}

fn model_answer(outcome: &Outcome) -> Answer {
    let Some(step) = outcome.trace.last() else { return Answer::Endless };
    for command in step.commands.as_array().into_iter().flatten() {
        let mut failure = &command["failure"];
        while !failure["previous"].is_null() {
            failure = &failure["previous"];
        }
        match (command["command"].as_str(), failure.is_null()) {
            (Some("CompleteWorkflow"), true) => return Answer::Value(command["result"].clone()),
            (Some("CompleteWorkflow" | "Panic"), false) => {
                return Answer::Error(failure["class"].as_str().unwrap_or_default().into(), failure["message"].as_str().unwrap_or_default().into());
            }
            _ => {}
        }
    }
    Answer::Endless
}

fn stopped(message: String) -> Class {
    let reason = message.split_once(STOP).map_or(message.as_str(), |(_, reason)| reason);
    match MODEL_STOPS.iter().any(|known| reason.starts_with(known)) {
        true => Class::Refused(message),
        false => Class::CheckerError(message),
    }
}

fn classified(php: &Answer, checked: Result<Vec<Outcome>, Error>) -> Class {
    let outcomes = match (checked, php) {
        (Ok(outcomes), _) => outcomes,
        (Err(Error::Check(message)), _) => return stopped(message),
        (Err(_), Answer::Compile(_)) => return Class::Agree,
        (Err(error), _) => return Class::Refused(error.to_string()),
    };
    let [settles, agrees] = ["Settles", "Agrees"].map(|rule| outcomes.iter().find(|outcome| outcome.rule == rule).unwrap());
    for outcome in [settles, agrees] {
        let message = || outcome.message.clone().unwrap_or_default();
        match outcome.verdict {
            Verdict::Error => return stopped(message()),
            Verdict::Undetermined | Verdict::Possible | Verdict::Vacuous => return Class::Refused(message()),
            Verdict::Holds | Verdict::Violated => {}
        }
    }
    let model = model_answer(settles);
    let has_unknown_message = |model: &Answer| match (model, php) {
        (Answer::Error(class, message), Answer::Error(thrown, text)) => class == thrown && message.is_empty() && text.contains(" given, called in "),
        _ => false,
    };
    if model != *php && !has_unknown_message(&model) {
        return Class::Disagree(model);
    }
    match agrees.verdict {
        Verdict::Holds => Class::Agree,
        _ => Class::Disagree(model_answer(agrees)),
    }
}

fn measured(seed: u64) -> Record {
    let source = program(seed);
    let directory = twa::temp_directory("generated").unwrap();
    std::fs::create_dir_all(directory.join("src")).unwrap();
    std::fs::write(directory.join("composer.json"), r#"{"autoload": {"psr-4": {"Generated\\": "src"}}}"#).unwrap();
    for (name, text) in [("Program", source.as_str()), ("Box", BOX), ("Suit", SUIT), ("Level", LEVEL), ("Mode", MODE)] {
        std::fs::write(directory.join(format!("src/{name}.php")), text).unwrap();
    }
    std::fs::write(directory.join("runner.php"), RUNNER).unwrap();
    let php = php_answer(&directory);
    let settings = json!({ "rules": {
        "Settles": { "never": { "or": ["finished", { "status": "stuck" }] } },
        "Agrees": agreement(&php)
    } });
    let checked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        Project::open(&directory)
            .and_then(|project| Cases::convert(&project, CLASS, &options(settings)))
            .and_then(|cases| cases.check(&directory.join("model")))
    }));
    std::fs::remove_dir_all(&directory).unwrap();
    let class = match checked {
        Ok(checked) => classified(&php, checked),
        Err(panic) => Class::CheckerError(panic.downcast_ref::<String>().cloned().unwrap_or_else(|| "panic".into())),
    };
    Record { seed, source, php, class }
}

fn shown(answer: &Answer) -> Value {
    match answer {
        Answer::Value(value) => json!({ "value": value }),
        Answer::Error(class, message) => json!({ "error": format!("{class}: {message}") }),
        Answer::Compile(message) => json!({ "compile": message }),
        Answer::Endless => json!("no end"),
    }
}

fn line(record: &Record) -> String {
    let (class, model) = match &record.class {
        Class::Agree => ("AGREE", shown(&record.php)),
        Class::Refused(reason) => ("REFUSED", json!(reason)),
        Class::Disagree(model) => ("DISAGREE", shown(model)),
        Class::CheckerError(message) => ("CHECKER_ERROR", json!(message)),
    };
    json!({ "class": class, "seed": record.seed, "php": shown(&record.php), "model": model, "source": record.source }).to_string()
}

#[test]
fn generated_programs_give_the_answer_of_php() {
    let seeds = std::env::var(COUNT_VARIABLE).map_or(SUITE_SEEDS, |count| 0..count.parse().unwrap());
    let next = AtomicU64::new(seeds.start);
    let records = Mutex::new(vec![]);
    std::thread::scope(|scope| {
        for _ in 0..WORKERS {
            scope.spawn(|| {
                loop {
                    let seed = next.fetch_add(1, Ordering::Relaxed);
                    if seed >= seeds.end {
                        break;
                    }
                    let record = measured(seed);
                    records.lock().unwrap().push(record);
                }
            });
        }
    });
    let mut records = records.into_inner().unwrap();
    records.sort_by_key(|record| record.seed);
    for record in &records {
        println!("{}", line(record));
    }
    let defects: Vec<String> = records.iter().filter(|record| !matches!(record.class, Class::Agree | Class::Refused(_))).map(line).collect();

    assert_eq!(defects, Vec::<String>::new());
}
