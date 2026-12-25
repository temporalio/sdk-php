const CONSTANT: &str = "Constant value must be a constant expression.";
const PERMITTED: [(&str, &str); 6] = [
    ("Cannot use `$this` in a static ", "."),
    ("Magic method `", "` must be public."),
    ("The `final` modifier is not allowed in a trait `as` adaptation", "."),
    ("Parameter `", "` cannot have the `final` modifier."),
    ("class `", "` cannot extend itself."),
    ("interface `", "` cannot extend itself."),
];

pub fn is_permitted(message: &str) -> bool {
    message == CONSTANT || PERMITTED.iter().any(|(start, end)| message.starts_with(start) && message.ends_with(end))
}
