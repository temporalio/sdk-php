use std::collections::BTreeSet;
use twa::graph::Colour::{Green, NotKnown, PossiblyRed, Red};
use twa::graph::{
    Argument, Call, CallId, Called, Colour, Function, FunctionId, Graph, ParameterId, Step, Target,
    Undecided, path_through, spread, spread_without,
};

const TIME: usize = 0;

fn to(rows: &[usize]) -> Target {
    Target::functions(rows.iter().copied().map(FunctionId::new).collect())
}

fn call(caller: usize, target: Target) -> Call {
    Call {
        caller: FunctionId::new(caller),
        site: 0,
        name: String::new(),
        line: 0,
        target,
        arguments: vec![],
    }
}

fn call_with(caller: usize, target: Target, value: Target) -> Call {
    Call {
        arguments: vec![Argument { position: 0, value }],
        ..call(caller, target)
    }
}

fn graph(functions: usize, calls: Vec<Call>) -> Graph {
    let function = |_| Function {
        name: String::new(),
        place: None,
        container: None,
    };
    Graph::new((0..functions).map(function).collect(), calls)
}

fn undecided_calls(graph: &Graph, root: usize, packages: &[usize]) -> Vec<usize> {
    let spread = spread(graph, &[FunctionId::new(TIME)]);
    let search = Undecided {
        spread: &spread,
        is_own: |function: FunctionId| !packages.contains(&function.row()),
    };
    let calls = search.calls_below(FunctionId::new(root)).into_iter();
    calls
        .filter(|call| !search.causes(*call).is_empty())
        .map(CallId::row)
        .collect()
}

fn colours(graph: &Graph, trusted: &[usize]) -> Vec<Colour> {
    let infected = [FunctionId::new(TIME)];
    let spread = spread(graph, &infected);
    let search = Undecided {
        spread: &spread,
        is_own: |_| true,
    };
    let trusted: BTreeSet<_> = trusted.iter().copied().map(CallId::new).collect();
    let possible = search.possible_without(&infected, &trusted);
    (0..graph.functions().len())
        .map(|row| spread.colour_with(&possible, FunctionId::new(row)))
        .collect()
}

#[test]
fn a_trusted_call_does_not_hide_the_other_undecided_call() {
    let calls = vec![
        call(1, Target::unknown("no type")),
        call(1, Target::unknown("no type")),
        call(2, to(&[1])),
    ];
    let graph = graph(3, calls);
    assert_eq!(undecided_calls(&graph, 2, &[]), [0, 1]);
    assert_eq!(colours(&graph, &[0]), [Red, NotKnown, NotKnown]);
    assert_eq!(colours(&graph, &[0, 1]), [Red, Green, Green]);
}

#[test]
fn a_trusted_call_does_not_hide_a_proof() {
    let (green, caller, outer) = (1, 2, 3);
    let before = graph(
        4,
        vec![call(caller, to(&[TIME, green])), call(outer, to(&[caller]))],
    );
    let after = graph(
        4,
        vec![call(caller, to(&[TIME])), call(outer, to(&[caller]))],
    );
    assert_eq!(
        colours(&before, &[]),
        [Red, Green, PossiblyRed, PossiblyRed]
    );
    assert_eq!(colours(&before, &[0]), [Red, Green, Green, Green]);
    assert_eq!(colours(&after, &[0]), [Red, Green, Red, Red]);
}

#[test]
fn a_trusted_call_in_a_cycle_makes_each_member_green() {
    let (first, second, caller) = (1, 2, 3);
    let calls = vec![
        call(first, to(&[second])),
        call(second, to(&[first])),
        call(second, Target::unknown("no type")),
        call(caller, to(&[first])),
    ];
    let graph = graph(4, calls);
    assert_eq!(undecided_calls(&graph, caller, &[]), [2]);
    assert_eq!(colours(&graph, &[]), [Red, NotKnown, NotKnown, NotKnown]);
    assert_eq!(colours(&graph, &[2]), [Red, Green, Green, Green]);
}

#[test]
fn a_trusted_call_does_not_hide_an_undecided_call_behind_it() {
    let (red, green, behind, caller) = (1, 2, 3, 4);
    let calls = vec![
        call(red, to(&[TIME])),
        call(behind, Target::unknown("no type")),
        call(caller, to(&[red, green, behind])),
    ];
    let graph = graph(5, calls);
    assert_eq!(undecided_calls(&graph, caller, &[]), [1, 2]);
    assert_eq!(colours(&graph, &[2]), [Red, Red, Green, NotKnown, NotKnown]);
    assert_eq!(colours(&graph, &[1, 2]), [Red, Red, Green, Green, Green]);
}

#[test]
fn a_call_of_an_undecided_package_function_starts_at_the_own_code() {
    let (deep, package, own, root) = (1, 2, 3, 4);
    let calls = vec![
        call(deep, Target::unknown("no type")),
        call(package, to(&[deep])),
        call(own, to(&[package])),
        call(root, to(&[own])),
    ];
    let graph = graph(5, calls);
    assert_eq!(undecided_calls(&graph, root, &[deep, package]), [2]);
}

#[test]
fn a_given_function_is_below_the_root_only_when_it_is_called() {
    let (map, keeps, called, kept, root) = (1, 2, 3, 4, 5);
    let parameter = ParameterId {
        function: FunctionId::new(map),
        position: 0,
    };
    let calls = vec![
        call(map, Target::parameter(parameter)),
        call(called, Target::unknown("no type")),
        call(kept, Target::unknown("no type")),
        call_with(root, to(&[map]), to(&[called])),
        call_with(root, to(&[keeps]), to(&[kept])),
    ];
    let graph = graph(6, calls);
    assert_eq!(undecided_calls(&graph, root, &[map, keeps]), [1]);
}

#[test]
fn a_red_call_is_not_an_undecided_call() {
    let graph = graph(
        2,
        vec![call(1, to(&[TIME])), call(1, Target::unknown("no type"))],
    );
    assert_eq!(undecided_calls(&graph, 1, &[]), [1]);
}

fn path_of(graph: &Graph, call: usize) -> Vec<Step> {
    let spread = spread(graph, &[FunctionId::new(TIME)]);
    let search = Undecided {
        spread: &spread,
        is_own: |_| true,
    };
    path_through(graph, &spread.possible, &search.causes(CallId::new(call)))
}

fn step(call: usize, called: Called) -> Step {
    Step {
        call: CallId::new(call),
        called,
    }
}

fn function(row: usize) -> Called {
    Called::Function {
        function: FunctionId::new(row),
        choices: 1,
    }
}

#[test]
fn the_path_of_a_value_that_is_not_known_ends_at_the_call_of_the_parameter() {
    let (map, root) = (1, 2);
    let parameter = Target::parameter(ParameterId {
        function: FunctionId::new(map),
        position: 0,
    });
    let calls = vec![
        call(map, parameter),
        call_with(root, to(&[map]), Target::unknown("no type")),
    ];
    let expected = [step(1, function(map)), step(0, Called::NotKnown("no type"))];
    assert_eq!(path_of(&graph(3, calls), 1), expected);
}

#[test]
fn a_red_path_is_stronger_than_a_shorter_path_to_a_target_that_is_not_known() {
    let (red, root) = (1, 2);
    let calls = vec![
        call(red, to(&[TIME])),
        call(root, to(&[red]).join(Target::unknown("no type"))),
    ];
    let expected = [step(1, function(red)), step(0, function(TIME))];
    assert_eq!(path_of(&graph(3, calls), 1), expected);
}

#[test]
fn a_trusted_red_call_does_not_hide_its_parameter() {
    let (both, wrapper, caller) = (1, 2, 3);
    let parameter = |row| {
        Target::parameter(ParameterId {
            function: FunctionId::new(row),
            position: 0,
        })
    };
    let calls = vec![
        call(both, to(&[TIME])),
        call(both, parameter(both)),
        call_with(wrapper, to(&[both]), parameter(wrapper)),
        call_with(caller, to(&[wrapper]), to(&[TIME])),
    ];
    let graph = graph(4, calls);
    let trusted = BTreeSet::from([CallId::new(2)]);
    let spread = spread_without(&graph, &[FunctionId::new(TIME)], trusted);
    let colours = [both, wrapper, caller].map(|row| spread.colour(FunctionId::new(row)));
    assert_eq!(colours, [Red, Green, PossiblyRed]);
}
