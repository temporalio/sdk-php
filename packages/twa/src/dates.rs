const MONTHS: [&str; 24] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
    "jan",
    "feb",
    "mar",
    "apr",
    "jun",
    "jul",
    "aug",
    "sep",
    "sept",
    "oct",
    "nov",
    "dec",
];

#[derive(Clone, Copy, PartialEq)]
enum Token<'a> {
    Number(&'a str),
    Word(&'a str),
    Mark(char),
}

pub fn names_a_full_date(text: &str) -> bool {
    let text = text.to_ascii_lowercase();
    let tokens = tokens(&text);
    let has_month = tokens.iter().any(|token| matches!(token, Token::Word(word) if MONTHS.contains(word)));

    (0..tokens.len()).any(|at| {
        let before = at.checked_sub(1).map(|before| tokens[before]);
        starts_a_date(before, &tokens[at..]) || has_month && is_year(&tokens, at)
    })
}

fn starts_a_date(before: Option<Token>, tokens: &[Token]) -> bool {
    use Token::{Mark, Number, Word};
    match tokens {
        [Mark('@'), Number(_), ..] | [Mark('@'), Mark('-'), Number(_), ..] => true,
        [Number(digits), ..] if matches!(digits.len(), 7 | 8 | 14) => before != Some(Mark('.')),
        [Number(year), Word("w"), Number(_), ..] | [Number(year), Mark('-'), Word("w"), Number(_), ..] => year.len() == 4,
        [Number(year), Mark('-'), Number(_), ..] if year.len() == 4 => true,
        [Number(year), Mark('.'), Number(day), ..] if year.len() == 4 && day.len() == 3 => true,
        [Number(_), Mark('-'), Word(month), Mark('-'), Number(_), ..] | [Word(month), Mark('-'), Number(_), Mark('-'), Number(_), ..] => MONTHS.contains(month),
        [Number(first), Mark(left), Number(second), Mark(right), Number(third), ..] if left == right && second.len() <= 2 => match left {
            '-' => first.len() == 2 || third.len() == 4,
            '/' => first.len() == 4 || matches!(third.len(), 2 | 4),
            '.' => first.len() <= 2 && third.len() == 4,
            ':' => first.len() == 4,
            _ => false,
        },
        _ => false,
    }
}

fn is_year(tokens: &[Token], at: usize) -> bool {
    let is_part_of_a_time = matches!(tokens.get(at + 1), Some(Token::Mark(':')));
    let is_a_zone = match at.checked_sub(1).map(|before| tokens[before]) {
        Some(Token::Mark('+')) => true,
        Some(Token::Mark('-')) => !at.checked_sub(2).is_some_and(|word| matches!(tokens[word], Token::Word(_))),
        _ => false,
    };
    matches!(tokens[at], Token::Number(digits) if digits.len() == 4) && !is_part_of_a_time && !is_a_zone
}

fn tokens(text: &str) -> Vec<Token<'_>> {
    let mut tokens = Vec::new();
    let mut rest = text;
    while let Some(first) = rest.chars().next() {
        let same = |other: char| match first {
            '0'..='9' => other.is_ascii_digit(),
            _ => first.is_alphabetic() && other.is_alphabetic(),
        };
        let end = rest.find(|other| !same(other)).unwrap_or(rest.len()).max(first.len_utf8());
        let (token, after) = rest.split_at(end);
        tokens.push(match first {
            '0'..='9' => Token::Number(token),
            _ if first.is_alphabetic() => Token::Word(token),
            _ => Token::Mark(first),
        });
        rest = after;
    }
    tokens
}

#[cfg(test)]
mod tests {
    use super::names_a_full_date;

    #[test]
    fn text_with_a_full_date() {
        let dates = [
            "2024-01-01",
            "2024-01-01T12:00:00.5+02:00",
            "2024/1/2",
            "2024-03",
            "01.03.2024",
            "3/1/24",
            "24-03-01",
            "20240301T120000",
            "2024-061",
            "2024.061",
            "2024-W10-1",
            "1 March 2024",
            "March 1st, 2024",
            "01-Mar-24",
            "Fri, 01 Mar 2024 12:00:00 -0500",
            "2024:03:01 12:00:00",
            "@0",
            "@-5",
            "last day of March 2024",
            "2024-03-01 +1 day",
        ];

        assert_eq!(dates.into_iter().filter(|text| !names_a_full_date(text)).collect::<Vec<_>>(), Vec::<&str>::new());
    }

    #[test]
    fn text_that_needs_the_clock() {
        let texts = [
            "",
            "now",
            "today",
            "+1 day",
            "next Monday",
            "first day of february",
            "12:30",
            "11:20:15.12345678",
            "2024",
            "25 December",
            "12/25",
            "12-25",
            "1 March 12:30 +0200",
            "1 March 12:30 -0500",
            "Friday 10:00 +0200",
            "+2024 seconds",
            "UTC",
        ];

        assert_eq!(texts.into_iter().filter(|text| names_a_full_date(text)).collect::<Vec<_>>(), Vec::<&str>::new());
    }
}
