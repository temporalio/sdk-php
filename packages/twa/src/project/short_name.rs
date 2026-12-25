pub fn short_name(class: &str) -> &str {
    class.rsplit('\\').next().unwrap_or(class)
}
