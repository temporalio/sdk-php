const NAMES_BEFORE_A_YEAR: [&str; 13] = [
    "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec", "w",
];
const LETTERS_OF_A_MONTH: usize = 3;
const DIGITS_OF_A_YEAR: usize = 4;
const LENGTHS_WITHOUT_SEPARATORS: [usize; 2] = [8, 14];

pub fn is_absolute(text: &str) -> bool {
    text.trim_start().starts_with('@') || has_a_date_of_numbers(text) || has_a_named_date(text)
}

fn has_a_date_of_numbers(text: &str) -> bool {
    let is_outside = |letter: char| !(letter.is_ascii_digit() || matches!(letter, '-' | '/' | '.'));
    text.split(is_outside).any(is_a_date_of_numbers)
}

fn is_a_date_of_numbers(text: &str) -> bool {
    let separators = ['-', '/', '.'];
    let numbers = text.trim_matches(separators);
    let separator = numbers.chars().find(|letter| separators.contains(letter));
    let lengths: Vec<_> = numbers.split(separators).map(str::len).collect();
    match (lengths.as_slice(), separator) {
        ([length], _) => LENGTHS_WITHOUT_SEPARATORS.contains(length),
        ([DIGITS_OF_A_YEAR, 1..=2], Some('-')) => true,
        ([DIGITS_OF_A_YEAR, 1..=2, 1..=2], Some('-' | '/')) => true,
        ([1..=2, 1..=2, DIGITS_OF_A_YEAR], _) => true,
        _ => false,
    }
}

fn has_a_named_date(text: &str) -> bool {
    let mut names = text.split(|letter: char| !letter.is_ascii_alphabetic());
    let mut numbers = text.split(|letter: char| !letter.is_ascii_digit());
    names.any(is_before_a_year) && numbers.any(|number| number.len() == DIGITS_OF_A_YEAR)
}

fn is_before_a_year(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    let start = name.get(..LETTERS_OF_A_MONTH).unwrap_or(&name);
    NAMES_BEFORE_A_YEAR.contains(&start)
}
