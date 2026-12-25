use twa_php::language::drops_results;

#[test]
fn a_walk_drops_the_results_of_its_function() {
    assert_eq!(["array_walk", "array_walk_recursive", "array_map", "array_filter", "usort"].map(drops_results), [true, true, false, false, false]);
}
