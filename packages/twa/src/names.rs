pub fn without_positions(name: &str) -> String {
    let mut text = String::new();
    for letter in name.chars() {
        if letter == '}' {
            while let Some(end) = start_of_a_last_number(&text) {
                text.truncate(end);
            }
        }
        text.push(letter);
    }
    text
}

fn start_of_a_last_number(text: &str) -> Option<usize> {
    let (before, number) = text.rsplit_once(':')?;
    let is_a_number = !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit());
    is_a_number.then_some(before.len())
}
