use super::tree::{Kind, Tree};

const WORDS: [&str; 6] = ["'a'", "'b'", "'c'", "''", "'7'", "'1.5'"];
const NUMBERS: [&str; 13] = ["0", "1", "2", "3", "-1", "7", "10", "255", "9223372036854775807", "NAN", "1.5", "-0.0", "1e308"];
const STARTS: &str = "$n = 1; $t = 'a'; $r = [1, 'a' => 2]; $s = []; $y = 2; $o = new C0(1); $x = null; $f = fn($x = 1) => $x;\n";
const LIMIT: usize = 4;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Want {
    Any,
    Number,
    Text,
    List,
    Object,
    Call,
    Truth,
}

const WANTS: [Want; 7] = [Want::Any, Want::Number, Want::Text, Want::List, Want::Object, Want::Call, Want::Truth];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Scope {
    Main,
    Function(usize),
    Method,
    Static,
    Generator,
    Closure,
}

pub struct Maker {
    state: u64,
    scope: Scope,
    loops: usize,
    counter: usize,
    depth: usize,
}

fn form(text: &str) -> String {
    text.replace('@', "\u{1}")
}

pub fn value(text: &str, trees: Vec<Tree>) -> Tree {
    Tree::new(Kind::Value, &form(text), trees)
}

pub fn line(text: &str, trees: Vec<Tree>) -> Tree {
    Tree::new(Kind::Statement, &form(text), trees)
}

fn starts(all: &[&str]) -> Tree {
    fixed(&all.join(" "), vec![])
}

fn block(text: &str, trees: Vec<Tree>) -> Tree {
    Tree::new(Kind::Block, &form(text), trees)
}

pub fn fixed(text: &str, trees: Vec<Tree>) -> Tree {
    Tree::new(Kind::Fixed, &form(text), trees)
}

impl Maker {
    pub fn new(seed: u64) -> Self {
        Self { state: seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5DEE_CE66, scope: Scope::Main, loops: 0, counter: 0, depth: 0 }
    }

    pub fn next(&mut self, count: usize) -> usize {
        self.state ^= self.state << 13;
        self.state ^= self.state >> 7;
        self.state ^= self.state << 17;

        (self.state >> 11) as usize % count
    }

    pub fn pick<'a>(&mut self, all: &[&'a str]) -> &'a str {
        all[self.next(all.len())]
    }

    pub fn program(&mut self) -> Tree {
        let mut parts = vec![fixed("<?php\n", vec![])];
        parts.extend(["C0", "C1 extends C0"].map(|class| self.class(class)));
        parts.extend((0..3).map(|number| self.function(number)));
        parts.push(self.generator());
        parts.push(self.generator_of_an_object());
        parts.push(line("function h(?int $x = null, array $y = [1], C0|string|null $z = null): int|array { return $y ?: $x ?? 1; }\n", vec![]));
        self.scope = Scope::Main;
        parts.push(fixed(STARTS, vec![]));
        for _ in 0..2 + self.next(5) {
            let statement = if self.next(3) > 0 {
                let body = self.body(1 + LIMIT / 3);
                line("try {\n@} catch (Throwable $e) { $x = @; }\n", vec![body, self.any_text(&["$e->getMessage()", "1", "$x"])])
            } else {
                self.statement()
            };
            parts.push(statement);
        }

        Tree::list(parts)
    }

    pub fn any_text(&mut self, all: &[&str]) -> Tree {
        let text = self.pick(all).to_string();

        value(&text, vec![])
    }

    fn class(&mut self, title: &str) -> Tree {
        let mut members = vec![];
        if title == "C0" {
            self.scope = Scope::Method;
            let bodies = [self.body(1), self.body(2), self.body(2)];
            let [first, second, third] = bodies;
            self.scope = Scope::Static;
            let last = self.body(2);
            members.push(line("public $a = @;\n", vec![self.constant()]));
            members.push(line("public $b;\n", vec![]));
            members.push(line("private $d = 1;\n", vec![]));
            members.push(line("public static $k = 1;\n", vec![]));
            members.push(line("public function d() { return $this->d; }\n", vec![]));
            members.push(line("public function e($x) { $this->d = $x; return $this->d; }\n", vec![]));
            members.push(line("public $c = [];\n", vec![]));
            members.push(block(
                "public function __construct($x = null) { $this->a = $x; $n = 1; $t = 'f'; $r = [5]; $s = []; $y = 2; $o = $this; @}\n",
                vec![first],
            ));
            members.push(block(
                "public function m0($x = 1, $y = null) { @@return $x; }\n",
                vec![starts(&["$n = 0;", "$r = [];", "$s = [];", "$t = 'e';", "$o = $this;"]), second],
            ));
            members.push(block(
                "public function m1(&$x) { @@return $this; }\n",
                vec![starts(&["$n = 1;", "$r = [2];", "$s = [];", "$t = 'e'; $y = 3;", "$o = $x;"]), third],
            ));
            members.push(block(
                "public static function m2($x = 2) { @@return $o; }\n",
                vec![starts(&["$n = 1;", "$r = [3];", "$s = [];", "$t = 'e'; $y = 3;", "$o = new static;"]), last],
            ));
        } else {
            self.scope = Scope::Method;
            let body = self.body(3);
            members.push(line("public $b = @;\n", vec![self.constant()]));
            members.push(block(
                "public function m0($x = 1, $y = null) { @@return @; }\n",
                vec![starts(&["$n = 0;", "$r = [4];", "$s = [];", "$t = 'e';", "$o = $this;"]), body, self.wanted(Want::Any)],
            ));
        }

        block(&format!("class {title}\n{{\n@}}\n"), vec![Tree::list(members)])
    }

    fn function(&mut self, number: usize) -> Tree {
        self.scope = Scope::Function(number);
        let sign = if number == 1 { "&" } else { "" };
        let body = self.body(2);
        let result = self.wanted(Want::Any);

        block(
            &format!("function f{number}({sign}$x = null, $n = 1, ...$r)\n{{ @@return @;\n}}\n"),
            vec![starts(&["$o = new C1(2);", "$t = 'b';", "$s = [];", "$y = 4;"]), body, result],
        )
    }

    fn generator(&mut self) -> Tree {
        self.scope = Scope::Generator;
        let bodies = vec![starts(&["$o = new C0;", "$r = [1];", "$t = 'c';", "$s = [];", "$y = 4;"]), self.body(3), self.body(2)];

        block("function g($x = 1, $n = 2)\n{ @@yield $n;\n@return $x; }\n", bodies)
    }

    fn generator_of_an_object(&mut self) -> Tree {
        self.scope = Scope::Generator;
        let start = starts(&["$x = $o->a;", "$n = 1;", "$r = [1];", "$t = 'c';", "$s = [];", "$y = 4;"]);
        let bodies = vec![start, self.body(2), self.wanted(Want::Any), self.body(2)];

        block("function j($o)\n{ @@$o->a = @;\nyield $o;\n$x = $o->a;\n@return $o->a; }\n", bodies)
    }

    fn body(&mut self, count: usize) -> Tree {
        let count = 1 + self.next(count.max(1));

        Tree::list((0..count).map(|_| self.statement()).collect())
    }

    fn inner(&mut self) -> Tree {
        self.depth += 1;
        let body = if self.depth > 2 { Tree::list(vec![self.simple()]) } else { self.body(2) };
        self.depth -= 1;

        body
    }

    fn last(&mut self) -> Tree {
        let loops = std::mem::take(&mut self.loops);
        let body = self.inner();
        self.loops = loops;

        body
    }

    fn in_loop(&mut self) -> Tree {
        self.loops += 1;
        let body = self.inner();
        self.loops -= 1;

        body
    }

    fn statement(&mut self) -> Tree {
        if self.depth > 2 {
            return self.simple();
        }
        let truth = |own: &mut Self| own.wanted(Want::Truth);
        match self.next(26) {
            0 | 1 => line("if (@) {\n@}\n", vec![truth(self), self.inner()]),
            2 => line("if (@) {\n@} else {\n@}\n", vec![truth(self), self.inner(), self.inner()]),
            3 | 4 => {
                self.counter += 1;
                let name = format!("$k{}", self.counter);

                line(&format!("for ({name} = 0; {name} < {}; {name}++) {{\n@}}\n", 1 + self.next(3)), vec![self.in_loop()])
            }
            5 => {
                self.counter += 1;
                let name = format!("$k{}", self.counter);

                line(&format!("{name} = 0; while ({name}++ < 3 && @) {{\n@}}\n"), vec![truth(self), self.in_loop()])
            }
            6 => {
                self.counter += 1;
                let name = format!("$k{}", self.counter);

                line(&format!("{name} = 0; do {{\n@}} while (++{name} < 2 && @);\n"), vec![self.in_loop(), truth(self)])
            }
            7 | 8 => line("foreach (@ as $v) {\n@}\n", vec![self.wanted(Want::List), self.in_loop()]),
            9 => line("foreach (@ as $q => $v) {\n@}\n", vec![self.wanted(Want::List), self.in_loop()]),
            10 => {
                let target = self.pick(&["$r", "$s", "$o->c", "$r['a']"]).to_string();

                line(&format!("foreach ({target} as $q => &$w) {{\n@}}\n"), vec![self.in_loop()])
            }
            11 if !self.is_class() => line("foreach (g(@, @) as $q => $v) {\n@}\n", vec![self.wanted(Want::Any), self.wanted(Want::Number), self.in_loop()]),
            12 | 13 => {
                let class = self.pick(&["Exception", "Error", "TypeError", "Throwable"]);

                line(&format!("try {{\n@}} catch ({class} $e) {{\n@}}\n"), vec![self.inner(), self.inner()])
            }
            14 => line("try {\n@} finally {\n@}\n", vec![self.inner(), self.last()]),
            15 => line("try {\n@} catch (Exception $e) {\n@} finally {\n@}\n", vec![self.inner(), self.inner(), self.last()]),
            16 => {
                self.loops += 1;
                let parts = vec![self.wanted(Want::Any), self.constant(), self.inner(), self.constant(), self.inner(), self.inner()];
                self.loops -= 1;

                line("switch (@) {\ncase @:\n@break;\ncase @:\n@default:\n@}\n", parts)
            }
            17 if !self.is_class() => line("foreach (j($o) as $v) {\n$o->a = @;\n@}\n", vec![self.wanted(Want::Any), self.in_loop()]),
            _ => self.simple(),
        }
    }

    fn simple(&mut self) -> Tree {
        match self.next(30) {
            0..=2 => line("$n = @;\n", vec![self.wanted(Want::Number)]),
            3 => line("$t = @;\n", vec![self.wanted(Want::Text)]),
            4 | 5 => line("$r = @;\n", vec![self.wanted(Want::List)]),
            6 | 7 => line("$x = @;\n", vec![self.wanted(Want::Any)]),
            8 => line("$o = @;\n", vec![self.wanted(Want::Object)]),
            9 => line("$f = @;\n", vec![self.wanted(Want::Call)]),
            10..=12 => {
                let (place, given) = (self.place(), self.wanted(Want::Any));

                line("@ = @;\n", vec![place, given])
            }
            13 | 14 => {
                let (first, second) = (self.place(), self.place());

                line("@ = &@;\n", vec![first, second])
            }
            15 => {
                let operator = self.pick(&["+=", "-=", "*=", ".=", "??="]).to_string();

                line(&format!("@ {operator} @;\n"), vec![self.place(), self.wanted(Want::Number)])
            }
            16 => {
                let text = self.pick(&["$r['a']", "$r[0]", "$o->a", "$o->b", "$o->c['a']", "$s['b']"]).to_string();

                line(&format!("unset({text});\n"), vec![])
            }
            17 => {
                let target = self.pick(&["[$x, $n]", "['a' => $x]", "[, $x]", "[$n, [$x]]", "[$r[0], $o->a]", "[&$x]"]).to_string();
                let given = if target.contains('&') { value("$r", vec![]) } else { self.wanted(Want::List) };

                line(&format!("{target} = @;\n"), vec![given])
            }
            18 => {
                let step = self.pick(&["++", "--"]).to_string();

                line(&format!("$n{step};\n"), vec![])
            }
            19 => match self.next(3) {
                0 => line("throw new Exception(@);\n", vec![value("'x'", vec![])]),
                1 => line("throw @;\n", vec![value("new Error('y')", vec![])]),
                _ => self.leave(),
            },
            20 | 21 => self.leave(),
            22 => line("$x = outside(@);\n", vec![self.wanted(Want::Any)]),
            28 => line("$w = new C0(1);\n$w->{outside() ? 'b' : 'c'} = @;\n$x = $w->b;\n", vec![self.wanted(Want::Any)]),
            23 => line("$x = outside(@, @);\n", vec![self.wanted(Want::Object), self.wanted(Want::Any)]),
            24 if self.scope == Scope::Generator => line("$x = yield @;\n", vec![self.wanted(Want::Any)]),
            25 if self.scope == Scope::Generator => line("yield @ => @;\n", vec![self.wanted(Want::Text), self.wanted(Want::Any)]),
            24 => line("echo @;\n", vec![self.wanted(Want::Number)]),
            26 => {
                self.counter += 1;
                let name = format!("$z{}", self.counter);

                line(&format!("static {name} = @; {name} = @;\n"), vec![self.constant(), self.wanted(Want::Any)])
            }
            27 if self.scope == Scope::Main => {
                line("$h = g(@, @);\n$x = $h->current(); $h->send(@);\n", vec![self.wanted(Want::Any), self.wanted(Want::Number), self.wanted(Want::Any)])
            }
            _ => line("@;\n", vec![self.wanted(Want::Any)]),
        }
    }

    fn leave(&mut self) -> Tree {
        match self.next(3) {
            0 if self.loops > 0 => line("break;\n", vec![]),
            1 if self.loops > 0 => line("continue;\n", vec![]),
            _ if self.scope != Scope::Main => line("return @;\n", vec![self.wanted(Want::Any)]),
            _ => line("$x = @;\n", vec![self.wanted(Want::Any)]),
        }
    }

    fn place(&mut self) -> Tree {
        let text =
            self.pick(&["$x", "$n", "$y", "$r['a']", "$r[0]", "$r[]", "$r['b'][1]", "$o->a", "$o->b", "$o->c['a']", "$o->c[]", "$s['b']", "$x"]).to_string();
        if self.next(8) == 0 {
            return fixed("$r[@]", vec![self.wanted(Want::Number)]);
        }
        if self.next(12) == 0 {
            return fixed("$o->{@ ? 'a' : 'b'}", vec![self.any_text(&["outside()", "outside(1)", "$x"])]);
        }

        fixed(&text, vec![])
    }

    fn constant(&mut self) -> Tree {
        let text = self.pick(&["null", "0", "1", "'a'", "[]", "[1, 2]", "['a' => 1]", "true", "1.5"]).to_string();

        value(&text, vec![])
    }

    fn is_class(&self) -> bool {
        matches!(self.scope, Scope::Method | Scope::Static)
    }

    fn wanted(&mut self, want: Want) -> Tree {
        if self.depth > LIMIT {
            return self.leaf(want);
        }
        let want = if self.next(24) == 0 { WANTS[self.next(WANTS.len())] } else { want };
        self.depth += 1;
        let tree = self.expression(want);
        self.depth -= 1;

        tree
    }

    fn leaf(&mut self, want: Want) -> Tree {
        let text = match want {
            Want::Any => self.pick(&["$x", "$x", "$n", "$t", "$r", "$o", "null", "1", "'a'", "$o->a", "$r[0]"]).to_string(),
            Want::Number => self.pick(&["$n", "$n", NUMBERS[1], NUMBERS[2], "$n + 1"]).to_string(),
            Want::Text => self.pick(&["$t", "'a'", "\"$n\""]).to_string(),
            Want::List => self.pick(&["$r", "$r", "[1, 2]", "[]", "$o->c", "['a' => $x]"]).to_string(),
            Want::Object if self.is_class() => "$o".into(),
            Want::Object => self.pick(&["$o", "$o", "(new C0)", "(new C1($x))"]).to_string(),
            Want::Call => self.pick(&["fn($x = 1) => $x", "function ($x = 2) use ($n) { return $n; }", "function () use (&$x) { $x = 1; }"]).to_string(),
            Want::Truth => self.pick(&["$n > 1", "$x", "$x === null", "isset($r['a'])", "is_int($x)", "$n"]).to_string(),
        };

        value(&text, vec![])
    }

    fn expression(&mut self, want: Want) -> Tree {
        match want {
            Want::Number => match self.next(16) {
                0..=3 => {
                    let operator = self.pick(&["+", "-", "*", "%", "/", "&", "|", "^", "<<", ">>", "<=>", "**"]).to_string();

                    value(&format!("(@ {operator} @)"), vec![self.wanted(Want::Number), self.wanted(Want::Number)])
                }
                4 => value("count(@)", vec![self.wanted(Want::List)]),
                5 => value("strlen(@)", vec![self.wanted(Want::Text)]),
                6 => value("(int) @", vec![self.wanted(Want::Text)]),
                7 => value("(- @)", vec![self.wanted(Want::Number)]),
                8 => value("($n = @)", vec![self.wanted(Want::Number)]),
                9 => value("$n++", vec![]),
                10 => value("(@ ? @ : @)", vec![self.wanted(Want::Truth), self.wanted(Want::Number), self.wanted(Want::Number)]),
                11 => {
                    let number = self.pick(&NUMBERS).to_string();

                    value(&number, vec![])
                }
                _ => self.leaf(want),
            },
            Want::Text => match self.next(8) {
                0 | 1 => value("(@ . @)", vec![self.wanted(Want::Text), self.wanted(Want::Text)]),
                2 => value("\"a{$t}b\"", vec![]),
                3 => value("(string) @", vec![self.wanted(Want::Number)]),
                4 => {
                    let word = self.pick(&WORDS).to_string();

                    value(&word, vec![])
                }
                5 => value("gettype(@)", vec![self.wanted(Want::Any)]),
                _ => self.leaf(want),
            },
            Want::List => match self.next(12) {
                0 | 1 => value("[@, @]", vec![self.wanted(Want::Any), self.wanted(Want::Any)]),
                2 => value("['a' => @, 'b' => @]", vec![self.wanted(Want::Any), self.wanted(Want::Any)]),
                3 => value("[@ => @]", vec![self.wanted(Want::Number), self.wanted(Want::Any)]),
                4 => value("[...@, @]", vec![self.wanted(Want::List), self.wanted(Want::Any)]),
                5 => value("[@, &$x]", vec![self.wanted(Want::Any)]),
                6 => value("(@ + @)", vec![self.wanted(Want::List), self.wanted(Want::List)]),
                7 => value("(array) @", vec![self.wanted(Want::Any)]),
                8 => value("(@ ? @ : @)", vec![self.wanted(Want::Truth), self.wanted(Want::List), self.wanted(Want::List)]),
                _ => self.leaf(want),
            },
            Want::Object if self.is_class() => match self.next(4) {
                0 => value("(clone @)", vec![self.wanted(Want::Object)]),
                1 if self.scope == Scope::Method => value("$this", vec![]),
                _ => self.leaf(want),
            },
            Want::Object => match self.next(12) {
                0 | 1 => value("(new C0(@))", vec![self.wanted(Want::Any)]),
                2 => value("(new C1(@))", vec![self.wanted(Want::Any)]),
                3 => value("(clone @)", vec![self.wanted(Want::Object)]),
                4 => value("C0::m2(@)", vec![self.wanted(Want::Any)]),
                5 => value("C1::m2()", vec![]),
                6 => value("@->m1($x)", vec![self.wanted(Want::Object)]),
                7 => value("(@ ? @ : @)", vec![self.wanted(Want::Truth), self.wanted(Want::Object), self.wanted(Want::Object)]),
                _ => self.leaf(want),
            },
            Want::Call => match self.next(6) {
                0 => {
                    let (loops, scope) = (std::mem::take(&mut self.loops), std::mem::replace(&mut self.scope, Scope::Closure));
                    let body = self.inner();
                    (self.loops, self.scope) = (loops, scope);
                    let head = self.pick(&["use ($n, &$x, $o, $t, $r)", "use (&$r, $t, $n, $x, $o)", "use (&$o, $x, &$n, $r, &$t)"]).to_string();

                    value(
                        &format!("function ($u = 1, $y = 2) {head} {{ $n ??= 1; $s = []; $x ??= $u; $o ??= new stdClass; $r ??= []; $t ??= 'd';\n@}}"),
                        vec![body],
                    )
                }
                1 => value("fn($x = 3) => @", vec![self.wanted(Want::Any)]),
                2 => value("$o->m0(...)", vec![]),
                3 => value("C1::m2(...)", vec![]),
                _ => self.leaf(want),
            },
            Want::Truth => match self.next(19) {
                16 if !self.is_class() => value("(C0::m2(@) === C0::m2(@))", vec![self.leaf(Want::Any), self.leaf(Want::Any)]),
                17 => value("(@ === @)", vec![self.wanted(Want::Object), self.wanted(Want::Object)]),
                18 => match self.next(3) {
                    0 => value("is_object(@)", vec![self.wanted(Want::Any)]),
                    1 => value("(($n = @) === $n)", vec![self.any_text(&["NAN", "1", "1.5", "$n"])]),
                    _ => value("($n !== $n)", vec![]),
                },
                0..=2 => {
                    let operator = self.pick(&["<", "<=", ">", "==", "!=", "===", "!=="]).to_string();

                    value(&format!("(@ {operator} @)"), vec![self.wanted(Want::Number), self.wanted(Want::Number)])
                }
                3 => {
                    let operator = self.pick(&["===", "!==", "=="]).to_string();

                    value(&format!("(@ {operator} @)"), vec![self.wanted(Want::Any), self.wanted(Want::Any)])
                }
                4 | 5 => {
                    let operator = self.pick(&["&&", "||", "xor"]).to_string();

                    value(&format!("(@ {operator} @)"), vec![self.wanted(Want::Truth), self.wanted(Want::Truth)])
                }
                6 => value("(! @)", vec![self.wanted(Want::Truth)]),
                7 | 8 => {
                    let test = self.pick(&["is_int", "is_array", "is_null", "is_string", "is_callable"]).to_string();

                    value(&format!("{test}(@)"), vec![self.wanted(Want::Any)])
                }
                9 => {
                    let class = self.pick(&["C0", "C1", "Closure", "Exception"]).to_string();

                    value(&format!("(@ instanceof {class})"), vec![self.wanted(Want::Any)])
                }
                10 | 11 => {
                    let test = self.pick(&["isset($x)", "isset($r['a'])", "isset($o->a)", "empty($r[0])", "isset($o->c['a'])", "empty($x)"]).to_string();

                    value(&test, vec![])
                }
                _ => self.leaf(want),
            },
            Want::Any => match self.next(38) {
                0..=2 => {
                    let want = WANTS[1 + self.next(6)];

                    self.wanted(want)
                }
                3 => {
                    let access = self.pick(&["$r['a']", "$r[0]", "$r[1]", "$o->a", "$o->b", "$o->c", "$o->a->a", "$o?->b", "$r['b'][1]", "$t[0]"]).to_string();

                    value(&access, vec![])
                }
                4 => value("($r[@] ?? @)", vec![self.wanted(Want::Number), self.wanted(Want::Any)]),
                5 => value("($x ?? @)", vec![self.wanted(Want::Any)]),
                6 => value("($o->a ?: @)", vec![self.wanted(Want::Any)]),
                7..=9 => self.call(),
                10 if !self.is_class() => value("@->m0(@)", vec![self.wanted(Want::Object), self.wanted(Want::Any)]),
                11 if !self.is_class() => value("@->m0(@, @)", vec![self.wanted(Want::Object), self.wanted(Want::Any), self.wanted(Want::Any)]),
                12 | 13 => value("(@)(@)", vec![self.wanted(Want::Call), self.wanted(Want::Any)]),
                14 if self.scope == Scope::Main => value("$f(@)", vec![self.wanted(Want::Any)]),
                15 => value("($x = @)", vec![self.wanted(Want::Any)]),
                16 => value("($o->b = @)", vec![self.wanted(Want::Any)]),
                17 => value("($r[] = @)", vec![self.wanted(Want::Any)]),
                18 => {
                    let parts = vec![self.wanted(Want::Any), self.constant(), self.wanted(Want::Any), self.wanted(Want::Any)];

                    value("match (@) { @ => @, default => @ }", parts)
                }
                19 => value("(@ ? @ : @)", vec![self.wanted(Want::Truth), self.wanted(Want::Any), self.wanted(Want::Any)]),
                20 | 21 => value("outside(@)", vec![self.wanted(Want::Any)]),
                22 => value("outside()", vec![]),
                23 if !self.is_class() => {
                    value("(@ ? @ : @)(@)", vec![self.wanted(Want::Truth), self.wanted(Want::Call), self.leaf(Want::Any), self.wanted(Want::Any)])
                }
                24 => value("@->d()", vec![self.wanted(Want::Object)]),
                25 => value("@->e(@)", vec![self.wanted(Want::Object), self.wanted(Want::Any)]),
                26 => value("(C0::$k = @)", vec![self.wanted(Want::Any)]),
                27 => value("C0::$k", vec![]),
                30 => value("h(...@)", vec![self.wanted(Want::List)]),
                31 => value("h(...(@ ? [@] : []))", vec![self.wanted(Want::Truth), self.wanted(Want::Number)]),
                32 if self.scope == Scope::Main => value("f0(...@)", vec![self.wanted(Want::List)]),
                28 => value("h(@)", vec![self.wanted(Want::Any)]),
                29 => value("h(@, @)", vec![self.wanted(Want::Number), self.wanted(Want::List)]),
                _ => self.leaf(want),
            },
        }
    }

    fn call(&mut self) -> Tree {
        let first = if let Scope::Function(number) = self.scope { number + 1 } else { 0 };
        if first > 2 || matches!(self.scope, Scope::Method | Scope::Static | Scope::Generator) {
            return self.leaf(Want::Any);
        }
        let number = first + self.next(3 - first);
        if number == 1 {
            return value("f1($x, @)", vec![self.wanted(Want::Number)]);
        }

        value(&format!("f{number}(@, @)"), vec![self.wanted(Want::Any), self.wanted(Want::Number)])
    }
}
