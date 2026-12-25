use crate::checker::Model;

const ANSWERS: &[(&str, &str)] = &[
    ("KnownSame(List(<<1, Opaque>>), List(<<2, Opaque>>))", "FALSE"),
    ("KnownSame(List(<<1, Opaque>>), List(<<1, 2>>))", "Opaque"),
    ("KnownSame(List(<<Opaque>>), List(<<1, 2>>))", "FALSE"),
    ("KnownSame([class |-> \"A\", x |-> Opaque], \"a\")", "FALSE"),
    ("KnownSame(\"1\", 1)", "FALSE"),
    ("KnownSame(List(<<\"a\">>), List(<<\"a\">>))", "TRUE"),
    ("KnownSame(Opaque, 1)", "Opaque"),
    ("KnownEqual(\"\", Null)", "TRUE"),
    ("KnownEqual(\"\", \"a\")", "FALSE"),
    ("KnownKind(-1, {\"int\"})", "TRUE"),
    ("KnownKind(\"a\", {\"int\"})", "FALSE"),
    ("KnownKind(Opaque, {\"int\"})", "Opaque"),
    ("KnownInteger(\"\")", "0"),
    ("KnownInteger(\"5\")", "Opaque"),
    ("KnownInteger(TRUE)", "1"),
    ("KnownItems(List(<<1>>))", "List(<<1>>)"),
    ("KnownItems([object |-> 1])", "Opaque"),
    ("KnownInteger(<<>>)", "0"),
    ("KnownRange(<<3, 1>>)", "List(<<3, 2, 1>>)"),
    ("KnownRange(<<1, 3, 2>>)", "Opaque"),
    ("KnownFilled(List(<<\"a\", 2>>), Opaque)", "<<Entry(\"a\", Opaque), Entry(2, Opaque)>>"),
    ("KnownFilled(List(<<Opaque>>), 1)", "Opaque"),
    ("KnownIn(<<1, List(<<Opaque, 1>>), TRUE>>)", "TRUE"),
    ("KnownIn(<<1, List(<<Opaque, 2>>), TRUE>>)", "Opaque"),
    ("KnownIn(<<\"1\", List(<<1, 2>>), TRUE>>)", "FALSE"),
    ("KnownIn(<<1, List(<<1, 2>>)>>)", "TRUE"),
    ("KnownSlice(<<List(<<1, 2, 3>>), 1>>)", "List(<<2, 3>>)"),
    ("KnownSlice(<<List(<<1, 2, 3>>), -2, 1>>)", "List(<<2>>)"),
    ("KnownSlice(<<List(<<1, 2, 3>>), 5, Null>>)", "<<>>"),
    ("KnownSlice(<<List(<<1>>), Opaque>>)", "Opaque"),
    ("KnownPart(<<\"abcd\", 1, 2>>)", "\"bc\""),
    ("KnownPart(<<\"abcd\", -2>>)", "\"cd\""),
    ("KnownPart(<<\"abcd\", 1, -2>>)", "\"b\""),
    ("KnownPart(<<\"abcd\", 7, 2>>)", "\"\""),
    ("KnownHasKey(\"a\", <<Entry(\"a\", Opaque)>>)", "TRUE"),
    ("KnownHasKey(Opaque, <<>>)", "Opaque"),
    ("KnownUnique(<<List(<<1, \"1\", 2>>)>>)", "<<Entry(0, 1), Entry(2, 2)>>"),
    ("KnownImplode(<<\", \", List(<<\"a\", 2, Null>>)>>)", "\"a, 2, \""),
    ("KnownImplode(<<\", \", List(<<\"a\", Opaque>>)>>)", "Opaque"),
    ("KnownSorted(<<List(<<3, 1, 2>>)>>)", "List(<<1, 2, 3>>)"),
    ("KnownSorted(<<List(<<\"b\", \"a\">>)>>)", "List(<<\"a\", \"b\">>)"),
    ("KnownSorted(<<List(<<\"b\", 1>>)>>)", "Opaque"),
    ("KnownFormat(<<\"%s is %d%%\", \"a\", 5>>)", "\"a is 5%\""),
    ("KnownFormat(<<\"%05d\", 5>>)", "Opaque"),
    ("KnownFormat(<<\"%s\">>)", "Opaque"),
    ("KnownFormat(<<\"%s\", Opaque>>)", "Opaque"),
];

const ERRORS: &[(&str, &str)] = &[
    ("DivisionError(5, 0, \"%\", \"Modulo by zero\")", "Raised(\"DivisionByZeroError\", \"Modulo by zero\")"),
    ("DivisionError(5, 2, \"%\", \"Modulo by zero\")", "Null"),
    ("DivisionError(Opaque, 0, \"/\", \"Division by zero\")", "Raised(\"DivisionByZeroError\", Opaque)"),
    ("DivisionError(Opaque, \"\", \"/\", \"Division by zero\")", "Opaque"),
    ("DivisionError(5, Opaque, \"%\", \"Modulo by zero\")", "Opaque"),
    ("ArithmeticError(\"abc\", 1, \"*\")", "Raised(\"TypeError\", \"Unsupported operand types: string * int\")"),
    ("ArithmeticError(\"5\", 1, \"*\")", "Opaque"),
    ("ArithmeticError(<<>>, 1, \"+\")", "Raised(\"TypeError\", \"Unsupported operand types: array + int\")"),
    ("ArithmeticError(<<>>, TRUE, \"+\")", "Raised(\"TypeError\", Opaque)"),
    ("ArithmeticError(<<>>, <<>>, \"+\")", "Null"),
    ("ArithmeticError(Null, TRUE, \"+\")", "Null"),
    ("CountError(<<List(<<Opaque>>)>>)", "Null"),
    ("CountError(<<5>>)", "Raised(\"TypeError\", \"count(): Argument #1 ($value) must be of type Countable|array, int given\")"),
    ("CountError(<<[object |-> 1]>>)", "Opaque"),
    ("JoinedError(\"a\", 1)", "Null"),
    ("JoinedError(\"a\", [object |-> 1])", "Opaque"),
    ("ComparedError(1, \"a\")", "Null"),
    ("ComparedError(1, [object |-> 1])", "Opaque"),
    ("KnownUnmatched(\"x\")", "\"Unhandled match case 'x'\""),
    ("KnownUnmatched([object |-> 1])", "Opaque"),
    ("NoObjectMessage(Null, \"greet\")", "\"Call to a member function greet() on null\""),
    ("NoObjectMessage(Opaque, \"greet\")", "Opaque"),
    ("ErrorOfUnknown(1)", "Null"),
];

fn verdict(name: &str, cases: &[(&str, &str)]) -> String {
    let differ = |(given, wanted): &(&str, &str)| format!("(IF ToString({given}) = ToString({wanted}) THEN {{}} ELSE {{ToString({given})}})");
    let all: Vec<_> = cases.iter().map(differ).collect();
    let model = format!(
        "---- MODULE Model ----\nEXTENDS LanguageValues\nVARIABLE wrong\nInit == wrong = {}\nNext == UNCHANGED wrong\nSpec == Init /\\ [][Next]_wrong\nStateKey == wrong\nBeforeTheBound == TRUE\nAreRight == wrong = {{}}\n====\n",
        all.join(" \\cup ")
    );
    let report = Model::of(name, &model).report("AreRight");

    if crate::checker::status(&report) == "ok" { "ok".into() } else { report }
}

#[test]
fn a_text_of_a_value_gives_the_answer_of_php() {
    assert_eq!(verdict("values", ANSWERS), "ok");
}

#[test]
fn a_text_of_an_error_gives_the_error_of_php() {
    assert_eq!(verdict("errors", ERRORS), "ok");
}
