use twa::graph::Colour::{Green, NotKnown, PossiblyRed, Red};
use twa::graph::{
    Argument, Call, CallId, Called, Cause, Colour, Function, FunctionId, Graph, Link, Mark,
    ParameterId, Target, path, spread,
};

fn id(row: usize) -> FunctionId {
    FunctionId::new(row)
}

fn first_parameter_of(row: usize) -> Target {
    Target::parameter(ParameterId {
        function: id(row),
        position: 0,
    })
}

fn to(rows: &[usize]) -> Target {
    Target::functions(rows.iter().copied().map(id).collect())
}

fn call(caller: usize, target: Target) -> Call {
    Call {
        caller: id(caller),
        site: 0,
        name: String::new(),
        line: 0,
        target,
        arguments: vec![],
    }
}

fn call_with(caller: usize, target: Target, argument: Target) -> Call {
    Call {
        arguments: vec![Argument {
            position: 0,
            value: argument,
        }],
        ..call(caller, target)
    }
}

fn graph_with_closures(functions: usize, containers: &[(usize, usize)], calls: Vec<Call>) -> Graph {
    let container = |row| {
        containers
            .iter()
            .find(|(closure, _)| *closure == row)
            .map(|(_, outer)| id(*outer))
    };
    let function = |row| Function {
        name: String::new(),
        place: None,
        container: container(row),
    };
    Graph::new((0..functions).map(function).collect(), calls)
}

fn graph(functions: usize, calls: Vec<Call>) -> Graph {
    graph_with_closures(functions, &[], calls)
}

fn colours(graph: &Graph, infected: usize) -> Vec<Colour> {
    let spread = spread(graph, &[id(infected)]);
    (0..graph.functions().len())
        .map(|row| spread.colour(id(row)))
        .collect()
}

fn steps(graph: &Graph, infected: usize, from: usize) -> Vec<(usize, usize, usize)> {
    let steps = path(graph, &spread(graph, &[id(infected)]).proven, id(from));
    let numbers = steps.iter().map(|step| match step.called {
        Called::Function { function, choices } => (step.call.row(), function.row(), choices),
        Called::NotKnown(reason) => panic!("{reason}"),
    });
    numbers.collect()
}

const TIME: usize = 0;

#[test]
fn a_caller_of_a_red_function_is_red() {
    let graph = graph(4, vec![call(1, to(&[TIME])), call(2, to(&[1]))]);
    assert_eq!(colours(&graph, TIME), [Red, Red, Red, Green]);
}

#[test]
fn a_function_that_a_red_function_calls_is_green() {
    let graph = graph(3, vec![call(1, to(&[2])), call(1, to(&[TIME]))]);
    assert_eq!(colours(&graph, TIME), [Red, Red, Green]);
}

#[test]
fn a_cycle_without_an_infection_is_green() {
    let graph = graph(3, vec![call(1, to(&[2])), call(2, to(&[1]))]);
    assert_eq!(colours(&graph, TIME), [Red, Green, Green]);
}

#[test]
fn a_cycle_is_red_when_its_first_member_is_red() {
    let graph = graph(
        3,
        vec![call(1, to(&[TIME])), call(1, to(&[2])), call(2, to(&[1]))],
    );
    assert_eq!(colours(&graph, TIME), [Red, Red, Red]);
}

#[test]
fn a_cycle_is_red_when_its_second_member_is_red() {
    let graph = graph(
        4,
        vec![
            call(1, to(&[2])),
            call(2, to(&[1])),
            call(2, to(&[TIME])),
            call(3, to(&[1])),
        ],
    );
    assert_eq!(colours(&graph, TIME), [Red, Red, Red, Red]);
    assert_eq!(steps(&graph, TIME, 3), [(3, 1, 1), (0, 2, 1), (2, TIME, 1)]);
}

#[test]
fn a_function_that_calls_its_parameter_gives_the_colour_to_its_caller() {
    let (map, gives_red, gives_green, green) = (1, 2, 3, 4);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call_with(gives_red, to(&[map]), to(&[TIME])),
        call_with(gives_green, to(&[map]), to(&[green])),
    ];
    let graph = graph(5, calls);
    assert_eq!(colours(&graph, TIME), [Red, Green, Red, Green, Green]);
    assert_eq!(steps(&graph, TIME, gives_red), [(1, map, 1), (0, TIME, 1)]);
}

#[test]
fn a_function_gives_its_parameter_further() {
    let (map, wrapper, caller) = (1, 2, 3);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call_with(wrapper, to(&[map]), first_parameter_of(wrapper)),
        call_with(caller, to(&[wrapper]), to(&[TIME])),
    ];
    let graph = graph(4, calls);
    assert_eq!(colours(&graph, TIME), [Red, Green, Green, Red]);
    assert_eq!(
        steps(&graph, TIME, caller),
        [(2, wrapper, 1), (1, map, 1), (0, TIME, 1)]
    );
}

#[test]
fn a_closure_calls_the_parameter_of_its_container() {
    let (map, wrapper, closure, caller) = (1, 2, 3, 4);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call_with(wrapper, to(&[map]), to(&[closure])),
        call(closure, first_parameter_of(wrapper)),
        call_with(caller, to(&[wrapper]), to(&[TIME])),
    ];
    let graph = graph_with_closures(5, &[(closure, wrapper)], calls);
    assert_eq!(colours(&graph, TIME), [Red, Green, Green, Green, Red]);
    assert_eq!(
        steps(&graph, TIME, caller),
        [(3, wrapper, 1), (1, map, 1), (0, closure, 1), (2, TIME, 1)]
    );
}

#[test]
fn a_call_of_a_closure_outside_its_container_is_not_known() {
    let (container, closure, stranger) = (1, 2, 3);
    let calls = vec![
        call(closure, first_parameter_of(container)),
        call(stranger, to(&[closure])),
    ];
    let graph = graph_with_closures(4, &[(closure, container)], calls);
    assert_eq!(colours(&graph, TIME), [Red, Green, Green, NotKnown]);
}

#[test]
fn a_target_that_is_not_known_makes_the_callers_grey() {
    let graph = graph(
        4,
        vec![call(1, Target::unknown("no type")), call(2, to(&[1]))],
    );
    assert_eq!(colours(&graph, TIME), [Red, NotKnown, NotKnown, Green]);
}

#[test]
fn red_is_stronger_than_grey() {
    let graph = graph(
        2,
        vec![call(1, Target::unknown("no type")), call(1, to(&[TIME]))],
    );
    assert_eq!(colours(&graph, TIME), [Red, Red]);
}

#[test]
fn a_given_function_that_is_not_known_makes_the_caller_grey() {
    let (map, caller) = (1, 2);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call_with(caller, to(&[map]), Target::unknown("a text")),
    ];
    assert_eq!(colours(&graph(3, calls), TIME), [Red, Green, NotKnown]);
}

#[test]
fn a_function_that_does_not_call_its_parameter_gives_no_colour() {
    let (keeps, caller) = (1, 2);
    let graph = graph(3, vec![call_with(caller, to(&[keeps]), to(&[TIME]))]);
    assert_eq!(colours(&graph, TIME), [Red, Green, Green]);
}

#[test]
fn some_red_targets_of_three_are_not_a_proof() {
    let (red, green, other_green, caller, outer) = (1, 2, 3, 4, 5);
    let calls = vec![
        call(red, to(&[TIME])),
        call(caller, to(&[red, green, other_green])),
        call(outer, to(&[caller])),
    ];
    let graph = graph(6, calls);
    assert_eq!(
        colours(&graph, TIME),
        [Red, Red, Green, Green, PossiblyRed, PossiblyRed]
    );
    assert_eq!(steps(&graph, TIME, caller), []);
}

#[test]
fn a_possible_cause_keeps_the_call_and_the_red_target() {
    let (red, green, caller) = (1, 2, 3);
    let calls = vec![call(red, to(&[TIME])), call(caller, to(&[green, red]))];
    let possible = spread(&graph(4, calls), &[id(TIME)]).possible;
    let link = |row| Link {
        function: id(row),
        mark: Mark::Red,
    };
    assert_eq!(
        possible.cause(link(caller)),
        Some(Cause::Called(CallId::new(1), link(red)))
    );
}

#[test]
fn three_red_targets_of_three_are_a_proof() {
    let (far, near, other, caller) = (1, 2, 3, 4);
    let calls = vec![
        call(far, to(&[near])),
        call(near, to(&[TIME])),
        call(other, to(&[TIME])),
        call(caller, to(&[far, near, other])),
    ];
    let graph = graph(5, calls);
    assert_eq!(colours(&graph, TIME), [Red, Red, Red, Red, Red]);
    assert_eq!(steps(&graph, TIME, caller), [(3, near, 3), (1, TIME, 1)]);
}

#[test]
fn all_targets_are_red_through_a_cycle() {
    let (first, second, caller) = (1, 2, 3);
    let calls = vec![
        call(first, to(&[second])),
        call(first, to(&[TIME])),
        call(second, to(&[first, caller])),
        call(caller, to(&[first, second])),
        call(caller, to(&[first])),
    ];
    assert_eq!(colours(&graph(4, calls), TIME), [Red, Red, Red, Red]);
}

#[test]
fn a_cycle_does_not_prove_itself() {
    let (first, second) = (1, 2);
    let calls = vec![call(first, to(&[TIME, second])), call(second, to(&[first]))];
    assert_eq!(
        colours(&graph(3, calls), TIME),
        [Red, PossiblyRed, PossiblyRed]
    );
}

#[test]
fn a_proven_path_is_stronger_than_a_shorter_possible_path() {
    let (green, far, near, caller) = (1, 2, 3, 4);
    let calls = vec![
        call(caller, to(&[TIME, green])),
        call(caller, to(&[far])),
        call(far, to(&[near])),
        call(near, to(&[TIME])),
    ];
    let graph = graph(5, calls);
    assert_eq!(colours(&graph, TIME), [Red, Green, Red, Red, Red]);
    assert_eq!(
        steps(&graph, TIME, caller),
        [(1, far, 1), (2, near, 1), (3, TIME, 1)]
    );
}

#[test]
fn the_path_is_the_shortest_proven_path() {
    let (one, two, three, caller) = (1, 2, 3, 4);
    let calls = vec![
        call(caller, to(&[two])),
        call(caller, to(&[one, three])),
        call(three, to(&[two])),
        call(two, to(&[one])),
        call(one, to(&[TIME])),
    ];
    assert_eq!(
        steps(&graph(5, calls), TIME, caller),
        [(1, one, 2), (4, TIME, 1)]
    );
}

#[test]
fn a_path_through_a_given_function_counts_each_step() {
    let (map, wrapper, near, far, caller) = (1, 2, 3, 4, 5);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call_with(wrapper, to(&[map]), first_parameter_of(wrapper)),
        call_with(caller, to(&[wrapper]), to(&[TIME])),
        call(caller, to(&[far])),
        call(far, to(&[near])),
        call(near, to(&[TIME])),
        call_with(caller, to(&[map]), to(&[TIME])),
    ];
    let graph = graph(6, calls);
    assert_eq!(steps(&graph, TIME, caller), [(6, map, 1), (0, TIME, 1)]);
}

#[test]
fn a_target_that_is_not_known_beside_a_red_target_is_not_a_proof() {
    let target = to(&[TIME]).join(Target::unknown("no type"));
    assert_eq!(
        colours(&graph(2, vec![call(1, target)]), TIME),
        [Red, PossiblyRed]
    );
}

#[test]
fn a_target_that_calls_nothing_beside_a_red_target_is_not_a_proof() {
    let target = to(&[TIME]).join(Target::nothing());
    assert_eq!(
        colours(&graph(2, vec![call(1, target)]), TIME),
        [Red, PossiblyRed]
    );
}

#[test]
fn one_target_of_two_that_calls_its_parameter_is_not_a_proof() {
    let (map, keeps, caller) = (1, 2, 3);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call_with(caller, to(&[map, keeps]), to(&[TIME])),
    ];
    assert_eq!(
        colours(&graph(4, calls), TIME),
        [Red, Green, Green, PossiblyRed]
    );
}

#[test]
fn two_targets_that_call_their_parameter_are_a_proof() {
    let (map, each, caller) = (1, 2, 3);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call(each, first_parameter_of(each)),
        call_with(caller, to(&[map, each]), to(&[TIME])),
    ];
    let graph = graph(4, calls);
    assert_eq!(colours(&graph, TIME), [Red, Green, Green, Red]);
    assert_eq!(steps(&graph, TIME, caller), [(2, map, 2), (0, TIME, 1)]);
}

#[test]
fn one_red_value_of_two_given_values_is_not_a_proof() {
    let (map, green, red, some, all) = (1, 2, 3, 4, 5);
    let calls = vec![
        call(map, first_parameter_of(map)),
        call(red, to(&[TIME])),
        call_with(some, to(&[map]), to(&[TIME, green])),
        call_with(all, to(&[map]), to(&[TIME, red])),
    ];
    let graph = graph(6, calls);
    assert_eq!(
        colours(&graph, TIME),
        [Red, Green, Green, Red, PossiblyRed, Red]
    );
    assert_eq!(steps(&graph, TIME, all), [(3, map, 1), (0, TIME, 2)]);
}

#[test]
fn a_red_target_beside_a_parameter_needs_a_red_parameter() {
    let (runs, green, gives_red, gives_green) = (1, 2, 3, 4);
    let calls = vec![
        call(runs, to(&[TIME]).join(first_parameter_of(runs))),
        call_with(gives_red, to(&[runs]), to(&[TIME])),
        call_with(gives_green, to(&[runs]), to(&[green])),
    ];
    assert_eq!(
        colours(&graph(5, calls), TIME),
        [Red, PossiblyRed, Green, Red, PossiblyRed]
    );
}

#[test]
fn a_possible_red_target_is_stronger_than_a_target_that_is_not_known() {
    let (green, both, unknown) = (1, 2, 3);
    let calls = vec![
        call(both, Target::unknown("no type")),
        call(both, to(&[TIME, green])),
        call(unknown, Target::unknown("no type")),
    ];
    assert_eq!(
        colours(&graph(4, calls), TIME),
        [Red, Green, PossiblyRed, NotKnown]
    );
}

#[test]
fn the_path_is_the_chain_of_the_real_calls() {
    let calls = vec![
        call(3, to(&[4])),
        call(3, to(&[2])),
        call(2, to(&[1])),
        call(1, to(&[4])),
        call(1, to(&[TIME])),
    ];
    assert_eq!(
        steps(&graph(5, calls), TIME, 3),
        [(1, 2, 1), (2, 1, 1), (4, TIME, 1)]
    );
}

#[test]
fn the_path_of_the_infected_function_is_empty() {
    assert_eq!(steps(&graph(1, vec![]), TIME, TIME), []);
}

#[test]
fn the_indexes_read_the_same_rows_in_both_directions() {
    let graph = graph(
        3,
        vec![call(1, to(&[TIME])), call_with(2, to(&[1]), to(&[TIME]))],
    );
    let calls_of: Vec<_> = (0..3).map(|row| graph.calls_of(id(row)).to_vec()).collect();
    let callers_of: Vec<_> = (0..3)
        .map(|row| graph.callers_of(id(row)).to_vec())
        .collect();
    let calls = |rows: &[usize]| rows.iter().copied().map(CallId::new).collect::<Vec<_>>();
    assert_eq!(calls_of, [calls(&[]), calls(&[0]), calls(&[1])]);
    assert_eq!(callers_of, [calls(&[0, 1]), calls(&[1]), calls(&[])]);
}
