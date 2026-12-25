const CONSTRUCTOR: &str = "::__construct";

pub fn construct(row: &str) -> String {
    match row.strip_suffix(CONSTRUCTOR) {
        Some(class) => format!("new {class}()"),
        None => format!("{row}()"),
    }
}
