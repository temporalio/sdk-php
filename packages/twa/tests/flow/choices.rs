use crate::tree::{run, tree};

#[test]
fn an_if_has_its_branches() {
    let code = "if ($x) { a(); } elseif (b($y)) { c(); } else { return; }";
    let expected = "2 if `$x` <x>
  2 #0 a()
else
  2 #1 b(y)
  2 if `b($y)` <y, #1>
    2 #2 c()
  else
    2 return _
";
    assert_eq!(run(code), expected);
}

#[test]
fn an_if_without_steps_is_not_there() {
    let code = "if ($x > a()) { }";
    let expected = "2 #0 a()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_negation_changes_the_answer() {
    let code = "if (!$x) a();
if ($x) b();
if ($x !== null) a();
if ($x === null) b();
if (isset($x)) a();
if (empty($x)) a();";
    let expected = "2 if not `$x` <x>
  2 #0 a()
3 if `$x` <x>
  3 #1 b()
4 if not `$x === null` <x>
  4 #2 a()
5 if `$x === null` <x>
  5 #3 b()
6 if not `$x === null` <x>
  6 #4 a()
7 if not `$x` <x>
  7 #5 a()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_key_keeps_the_meaning_of_the_condition() {
    let code = "if (($x ?? $y) === null) a();
if ($x ?? $y === null) a();
if (($z = $x) === null) a();
if ($z = $x) a();";
    let expected = "2 if not `$x === null` <x>
  2 %0 = x
else
  2 %0 = y
2 if `($x ?? $y) === null` <x, y>
  2 #0 a()
3 if `$x ?? $y === null` <x, y>
  3 #1 a()
4 z = x
4 if `$z === null` <x, z>
  4 #2 a()
5 z = x
5 if `$z` <z>
  5 #3 a()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_second_condition_runs_only_after_the_first() {
    let code = "if ($x && a() && !$y) b();
if (!($x || a())) b();";
    let expected = "2 if ((`$x` <x> and {2 #0 a()} `a()` <#0>) and not `$y` <y>)
  2 #1 b()
3 if (not `$x` <x> and {3 #2 a()} not `a()` <#2>)
  3 #3 b()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_logic_operator_is_a_choice() {
    let code = "$x and throw new Failure();
$x || a();";
    let expected = "2 if `$x` <x>
  2 #0 Failure::__construct()
  2 throw Failure
3 if `$x` <x>
else
  3 #1 a()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_conditional_value_goes_into_one_name() {
    let code = "$z = $x ? a() : b();
$z = $x ? a() : null;
$z = $x ?: b();";
    let expected = "2 if `$x` <x>
  2 #0 a()
  2 %0 = #0
else
  2 #1 b()
  2 %0 = #1
2 z = %0
3 if `$x` <x>
  3 #2 a()
3 z = #2
4 if `$x` <x>
  4 %1 = x
else
  4 #3 b()
  4 %1 = #3
4 z = %1
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_value_instead_of_null() {
    let code = "$z = $x['k'] ?? a();
$list[$y] ??= b();";
    let expected = "2 if not `$x['k'] === null` <x>
  2 %0 = x[]
else
  2 #0 a()
  2 %0 = #0
2 z = %0
3 if not `$list[$y] === null` <list, y>
else
  3 #1 b()
  3 list[] = #1
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_null_object_stops_the_whole_chain() {
    let code = "$z = $x?->go(a())->go(b())->next;";
    let expected = "2 if not `$x === null` <x>
  2 #2 a()
  2 #1 mixed::go(#2) on x
  2 #3 b()
  2 #0 mixed::go(#3) on #1
2 z = #0[]
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_switch_falls_into_the_next_case() {
    let code = "switch (a($x)) {
case 1: b(); break;
case c(): a();
case 3:
default: return;
}";
    let expected = "2 #0 a(x)
2 switch
  3 case `a($x) == 1` <x, #0>
    3 #1 b()
    3 break 1
  4 case {4 #2 c()} `a($x) == c()` <x, #0, #2>
    4 #3 a()
  5 case `a($x) == 3` <x, #0>
  6 default
    6 return _
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_continue_in_a_switch_leaves_the_switch() {
    let code =
        "foreach ($list as $i) { switch ($i) { case 1: continue; case 2: continue 2; } a(); }";
    let expected = "2 each `$list` <list>
  2 i = list[]
  2 switch
    2 case `$i == 1` <i>
      2 break 1
    2 case `$i == 2` <i>
      2 continue 2
  2 #0 a()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_match_asks_from_the_top() {
    let code = "$z = match ($x) {
1, a() => b(),
2 => c(),
default => throw new Failure(),
};";
    let expected = "3 if (`$x === 1` <x> or {3 #0 a()} `$x === a()` <x, #0>)
  3 #1 b()
  3 %0 = #1
else
  4 if `$x === 2` <x>
    4 #2 c()
  else
    5 #3 Failure::__construct()
    5 throw Failure
  3 %0 = #2
2 z = %0
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_match_of_conditions_has_their_keys() {
    let code = "match (true) { $x > 1 => a(), !$y => b(), default => null };";
    let expected = "2 if `$x > 1` <x>
  2 #0 a()
  2 %0 = #0
else
  2 if not `$y` <y>
    2 #1 b()
  2 %0 = #1
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_match_without_an_arm_throws() {
    let code = "match ($x) { 1 => a() };";
    let expected = "2 if `$x === 1` <x>
  2 #0 a()
else
  2 throw UnhandledMatchError
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_match_with_all_the_cases_of_an_enum_does_not_throw() {
    let code = "<?php
function side(Side $side) {
    return match ($side) { Side::Left => a(), Side::Right => b() };
}
";
    let expected = "3 if `$side === Side::Left` <side>
  3 #0 a()
  3 %0 = #0
else
  3 #1 b()
  3 %0 = #1
3 return %0 <side, #0, #1>
";
    assert_eq!(tree("side", code), expected);
}
