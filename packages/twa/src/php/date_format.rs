const RESETS: &str = "!|Uc";
const YEAR: &str = "yYxX";
const DAY_OF_YEAR: &str = "z";
const MONTH: &str = "mnMF";
const DAY: &str = "dj";
const TIME: &str = "gGhHisuv";
const ESCAPE: char = '\\';

pub fn is_complete(format: &str) -> bool {
    let letters = without_escaped(format);
    let has = |wanted: &str| letters.iter().any(|letter| wanted.contains(*letter));
    let has_a_day = has(DAY_OF_YEAR) || (has(MONTH) && has(DAY));
    has(RESETS) || (has(YEAR) && has_a_day && has(TIME))
}

fn without_escaped(format: &str) -> Vec<char> {
    let mut letters = vec![];
    let mut rest = format.chars();
    while let Some(letter) = rest.next() {
        if letter == ESCAPE {
            rest.next();
        } else {
            letters.push(letter);
        }
    }
    letters
}
