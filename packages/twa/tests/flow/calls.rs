use crate::tree::run;

#[test]
fn the_arguments_run_before_the_call() {
    let code = "a(b(), c($x));";
    let expected = "2 #1 b()
2 #2 c(x)
2 #0 a(#1, #2)
";
    assert_eq!(run(code), expected);
}

#[test]
fn the_object_runs_before_the_arguments() {
    let code = "Node::make(a())->go(b())->go(c());";
    let expected = "2 #3 a()
2 #2 Node::make(#3)
2 #4 b()
2 #1 Node::go(#4) on #2
2 #5 c()
2 #0 Node::go(#5) on #1
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_new_object_is_the_result_of_its_constructor() {
    let code = "$e = new Late(a());";
    let expected = "2 #1 a()
2 #0 Late::__construct(#1)
2 e = #0
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_named_argument_has_its_place() {
    let code = "in_array(haystack: a(), needle: b());";
    let expected = "2 #1 a()
2 #2 b()
2 #0 in_array(1: #1, 0: #2)
";
    assert_eq!(run(code), expected);
}

#[test]
fn the_last_parameter_takes_the_rest() {
    let code = "all($x, a(), $y);";
    let expected = "2 #1 a()
2 #0 all(x, #1, 1: y)
";
    assert_eq!(run(code), expected);
}

#[test]
fn an_unpacked_argument_gives_each_item() {
    let code = "a($x, ...$list);";
    let expected = "2 #0 a(x, ...list)
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_conversion_runs_after_the_arguments() {
    let code = "strcmp(new Text(), b());";
    let expected = "2 #2 Text::__construct()
2 #3 b()
2 #0 Text::__toString()
2 #1 strcmp(#2, #3)
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_yield_waits_for_a_value() {
    let code = "$z = yield a();
yield [$x, a(), ...$list];
yield;";
    let expected = "2 #0 a()
2 ~0 yield #0
2 z = ~0
3 #1 a()
3 ~1 yield [x, #1, ...list]
4 ~2 yield _
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_yield_from_gives_the_result_of_the_generator() {
    let code = "$z = yield from a();";
    let expected = "2 #0 a()
2 ~0 yield from #0
2 z = ~0
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_yield_runs_the_key_first() {
    let code = "yield a() => b();";
    let expected = "2 #0 a()
2 #1 b()
2 ~0 yield #1
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_closure_is_a_function() {
    let code = "$f = function () { a(); };
$g = fn () => b();
$h = a(...);
$f();";
    let expected = "2 f = {closure:run:2}
3 g = {closure:run:3}
4 h = a
5 #0 $f() on f
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_pipe_gives_its_value_to_the_function() {
    let code = "$z = a() |> b(...);";
    let expected = "2 #1 a()
2 #0 b(...)(#1) on b
2 z = #0
";
    assert_eq!(run(code), expected);
}

#[test]
fn an_implicit_call_is_in_the_tree() {
    let code = "$items = new Items();
$items[a()] = b();
$z = $items[c()];
echo new Text();";
    let expected = "2 #0 Items::__construct()
2 items = #0
3 #2 a()
3 #3 b()
3 #1 Items::offsetSet()
3 items[] = #3
4 #5 c()
4 #4 Items::offsetGet()
4 z = items[]
5 #8 Text::__construct()
5 #6 Text::__toString()
5 #7 echo()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_text_runs_its_parts() {
    let code = "$z = \"{$x->go(a())} and $y\";";
    let expected = "2 #1 a()
2 #0 mixed::go(#1) on x
2 z = _
";
    assert_eq!(run(code), expected);
}

#[test]
fn the_code_after_an_exit_does_not_run() {
    let code = "exit(a());";
    let expected = "2 #1 a()
2 #0 exit()
2 not known: the program ends
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_text_as_code_is_not_known() {
    let code = "eval(a());";
    let expected = "2 #0 a()
2 not known: the code is a text
";
    assert_eq!(run(code), expected);
}
