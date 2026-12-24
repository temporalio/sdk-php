use super::BUILT_IN;

pub fn is_built_in(name: &str) -> bool {
    matches!(name, "Stringable" | "Countable" | "Traversable" | "ArrayAccess" | "JsonSerializable" | "UnitEnum" | "DateTimeInterface")
        || BUILT_IN.iter().any(|(class, _)| *class == name)
}
