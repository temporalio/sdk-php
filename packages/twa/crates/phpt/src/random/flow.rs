use super::make::{Maker, fixed, line, value};
use super::tree::Tree;

const DECLARED: &str = "class C0\n{\npublic $a;\npublic $b;\npublic function __construct($x = null) { $this->a = $x; return null; }\n}\nfunction f1(&$x)\n{\n$x = 2;\nreturn null;\n}\nfunction g1($o)\n{\n$o->a = 1;\nyield 1;\n$x = $o->a;\nreturn $x;\n}\n";
const STARTS: &str = "$s = []; $x = 0; $y = 0; $z = null; $t = 'x';\n";
const CALL: &str = "$given = new C0(1); $x = f0($given, outside() ? $given : new C0(2), outside() ? 1 : null, outside() ? 'a' : 1);\n$x = $given->a;\n";
const DEPTH: usize = 3;
const TESTS: [&str; 10] = ["$u === 1", "$u === 1", "$v === 1", "$u === null", "$u", "is_int($v)", "$u === $v", "$o->a === 1", "$o->a === $p->a", "outside()"];
const VALUES: [&str; 9] = ["1", "2", "null", "'a'", "$u", "$v", "$x", "$o->a", "$p->a"];
const ALIASES: [&str; 5] = ["$p = $o;\n", "$p = outside() ? $o : new C0(2);\n", "$p = [$o][0];\n", "$v = &$u;\n", "$o->b = &$u;\n"];
const PLACES: [&str; 7] = ["$o->a", "$o->b", "$p->a", "$p->b", "$x", "$u", "$v"];

impl Maker {
    pub fn flow(&mut self) -> Tree {
        let guarded = |own: &mut Self| line("try {\n@} catch (Throwable $e) {\n$y = 1;\n}\n", vec![own.flow_statement(0)]);
        let body = Tree::list((0..4 + self.next(6)).map(|_| guarded(self)).collect());
        let parts = if self.next(2) == 0 {
            vec![fixed(DECLARED, vec![]), line("function f0($o, $p, $u, $v)\n{\n@@return $x;\n}\n", vec![fixed(STARTS, vec![]), body]), fixed(CALL, vec![])]
        } else {
            vec![
                fixed(DECLARED, vec![]),
                fixed("$o = new C0(1); $p = outside() ? $o : new C0(2); $u = outside() ? 1 : null; $v = outside() ? 'a' : 1;\n", vec![]),
                fixed(STARTS, vec![]),
                body,
            ]
        };

        Tree::list([vec![fixed("<?php\n", vec![])], parts].concat())
    }

    fn flow_block(&mut self, depth: usize) -> Tree {
        Tree::list((0..1 + self.next(2)).map(|_| self.flow_statement(depth + 1)).collect())
    }

    fn flow_test(&mut self) -> Tree {
        match self.next(4) {
            0 => value("(@ && @)", vec![self.any_text(&TESTS), self.any_text(&TESTS)]),
            1 => value("(@ || @)", vec![self.any_text(&TESTS), self.any_text(&TESTS)]),
            2 => value("!(@)", vec![self.any_text(&TESTS)]),
            _ => self.any_text(&TESTS),
        }
    }

    fn flow_statement(&mut self, depth: usize) -> Tree {
        let first = if depth < DEPTH { 0 } else { 8 };
        match first + self.next(26 - first) {
            0 | 1 => line("if (@) {\n@}\n", vec![self.flow_test(), self.flow_block(depth)]),
            2 => line("if (@) {\n@} else {\n@}\n", vec![self.flow_test(), self.flow_block(depth), self.flow_block(depth)]),
            3 | 4 => line("foreach ([1, 2, 3] as $k) {\n@}\n", vec![self.flow_block(depth)]),
            5 => line("foreach ([1, 2, 3] as $k) {\nif (@) { break; }\n@}\n", vec![self.flow_test(), self.flow_block(depth)]),
            6 => line("try {\n@} catch (Error $e) {\n$y = 1;\n@}\n", vec![self.flow_block(depth), self.flow_block(depth)]),
            7 => line("try {\n$z = null;\n$z->a = @;\n} catch (Error $e) {\n$y = 2;\n}\n", vec![self.any_text(&VALUES)]),
            8 => line("$x = @;\n", vec![self.flow_test()]),
            9 | 10 => line("$x = [$u, $v, $x, $y, $o->a, $p->a, $s];\n", vec![]),
            11 | 12 => line("$s[] = @;\n", vec![self.any_text(&VALUES)]),
            13 => line("$t = outside() ? @ : @;\n", vec![self.any_text(&["'u'", "'v'"]), self.any_text(&["'x'", "'s'"])]),
            14 => line("$$t = @;\n", vec![self.any_text(&VALUES)]),
            15 => line("$u = outside() ? 1 : null;\n", vec![]),
            16 => line("$o = new C0(@);\n", vec![self.any_text(&VALUES)]),
            17 => line(self.pick(&ALIASES), vec![]),
            18 => line("f1(@);\n", vec![value(self.pick(&PLACES), vec![])]),
            19 | 20 => {
                let test = self.pick(&TESTS);

                line(&format!("if (@) {{\nif ({test}) {{ throw new Exception('x'); }}\n}}\n$x = {test};\n"), vec![self.flow_test()])
            }
            21 => line("$p->a = @;\n$o->a = @;\n$x = $p->a;\n", vec![self.any_text(&VALUES), self.any_text(&VALUES)]),
            22 => line("$o->{outside() ? 'a' : 'b'} = @;\n$x = $o->a;\n", vec![self.any_text(&VALUES)]),
            23 => line("foreach (g1(@) as $k) {\n$o->a = @;\n}\n", vec![self.any_text(&["$o", "$p"]), self.any_text(&VALUES)]),
            _ => {
                let place = value(self.pick(&PLACES), vec![]);

                line("@ = @;\n", vec![place, self.any_text(&VALUES)])
            }
        }
    }
}
