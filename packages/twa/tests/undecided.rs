use twa::graph::{
    Argument, Call, CallId, Function, FunctionId, Graph, ParameterId, Target, Undecided, spread,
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
