use crate::tree::run;

#[test]
fn a_while_asks_before_the_body() {
    let code = "while (($z = a()) !== null) { b($z); }";
    let expected = "2 while {2 #0 a(); 2 z = #0} not `$z === null` <z, #0>
  2 #1 b(z)
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_do_while_asks_after_the_body() {
    let code = "do { a(); } while (b());";
    let expected = "2 do while {2 #1 b()} `b()` <#1>
  2 #0 a()
";
    assert_eq!(run(code), expected);
}

#[test]
fn an_endless_loop_has_only_a_break() {
    let code = "while (true) { if ($x) break; a(); }
for (;;) { while (1) { break 2; } }";
    let expected = "2 loop
  2 if `$x` <x>
    2 break 1
  2 #0 a()
3 loop
  3 loop
    3 break 2
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_for_has_a_next_step() {
    let code = "for ($i = a(), $j = 0; b(), $i < 3; $i++, c()) { yield $i; }";
    let expected = "2 #0 a()
2 i = #0
2 j = _
2 while {2 #1 b()} `$i < 3` <i>
  2 ~0 yield i
next
  2 i = _
  2 #2 c()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_foreach_gives_each_item() {
    let code = "foreach (a() as $k => $item) { yield $item; }
foreach ($list as [$p, $q]) yield $p;";
    let expected = "2 #0 a()
2 each `a()` <#0>
  2 item = #0[]
  2 k = ?
  2 ~0 yield item
3 each `$list` <list>
  3 p = list[][]
  3 q = list[][]
  3 ~1 yield p
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_foreach_with_a_reference_is_not_known() {
    let code = "foreach ($list as &$item) { $item = a(); }";
    let expected = "2 each `$list` <list>
  2 not known: a reference gives one value two names
  2 item = ?
  2 #0 a()
  2 item = #0
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_foreach_calls_the_iterator_in_the_loop() {
    let code = "foreach (new Items() as $item) { a(); }";
    let expected = "2 #1 Items::__construct()
2 each {2 #0 Items::getIterator()} `new Items()` <#0, #1>
  2 item = #1[]
  2 #2 a()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_yield_in_a_condition_runs_each_time() {
    let code = "while (yield a($x)) { b(); }";
    let expected = "2 while {2 #0 a(x); 2 ~0 yield #0} `yield a($x)` <x, #0>
  2 #1 b()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_label_and_a_jump() {
    let code = "again:
a();
if ($x) goto again;";
    let expected = "2 label again
3 #0 a()
4 if `$x` <x>
  4 goto again
";
    assert_eq!(run(code), expected);
}
