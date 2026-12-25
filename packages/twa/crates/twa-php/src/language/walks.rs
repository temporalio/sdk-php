pub fn drops_results(function: &str) -> bool {
    matches!(function, "array_walk" | "array_walk_recursive")
}
