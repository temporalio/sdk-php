use crate::tree::run;

#[test]
fn a_catch_has_its_classes() {
    let code = "try { a(); } catch (Late | RuntimeException $e) { b($e); } catch (\\Throwable) { } finally { c(); }";
    let expected = "2 try
  2 #0 a()
2 catch Late|RuntimeException e
  2 #1 b(e)
2 catch Throwable
finally
  2 #2 c()
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_throw_of_a_new_error() {
    let code = "throw new Late(a());";
    let expected = "2 #1 a()
2 #0 Late::__construct(#1)
2 throw Late
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_throw_of_the_caught_error() {
    let code = "try { a(); } catch (Late $e) { try { b(); } catch (Failure $f) { if ($x) throw $e; throw $f; } }";
    let expected = "2 try
  2 #0 a()
2 catch Late e
  2 try
    2 #1 b()
  2 catch Failure f
    2 if `$x` <x>
      2 throw caught 1
    2 throw caught 0
";
    assert_eq!(run(code), expected);
}

#[test]
fn an_error_with_a_new_value_is_not_the_caught_error() {
    let code = "try { a(); } catch (Late $e) { $e = new Failure(); throw $e; }";
    let expected = "2 try
  2 #0 a()
2 catch Late e
  2 #1 Failure::__construct()
  2 e = #1
  2 throw Failure
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_throw_of_a_typed_error() {
    let code = "try { a(); } catch (Late $e) { throw $e->getPrevious(); }
throw $x;";
    let expected = "2 try
  2 #0 a()
2 catch Late e
  2 #1 Late::getPrevious() on e
  2 throw Throwable
3 throw ?
";
    assert_eq!(run(code), expected);
}

#[test]
fn a_return_in_a_finally() {
    let code = "try { return a(); } finally { return b(); }";
    let expected = "2 try
  2 #0 a()
  2 return #0 <#0>
finally
  2 #1 b()
  2 return #1 <#1>
";
    assert_eq!(run(code), expected);
}
