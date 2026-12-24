use super::conditions::target_variable;
use super::{BLOCK_MARK, Compiler, unsupported};
use crate::ast::{At, Expr, Node};
use crate::error::Result;
use crate::routine::Place;

impl<'a> Compiler<'a> {
    pub(super) fn text_in(&mut self, target: &str, text: &str, at: &At) -> Result<String> {
        let Some((position, block)) = marks(text).find(|(_, block)| *block != target) else {
            return Ok(unmarked(text));
        };
        let start = text[..position].rfind('s').unwrap_or_default();
        let is_old_value = |(from, to): &(usize, usize)| {
            let is_index = text[*from..].starts_with('[') && text[..*from].ends_with(|symbol| is_name(symbol) || symbol == ']' || symbol == ')');
            *from <= start && position < *to && !is_index && !text[*from..*to].contains('@') && marks(&text[*from..*to]).all(|(_, other)| other == block)
        };
        let path = position + block.len() + 2 * BLOCK_MARK.len_utf8();
        let (from, to) = groups(text).into_iter().filter(is_old_value).min().unwrap_or((start, path + path_length(&text[path..])));
        if to == path {
            return unsupported(at, "value that the model reads after a step that can change it");
        }
        let value = self.text_in(block, &text[from..to], at)?;
        let place = self.carry(block, value, at)?;
        let following = self.text_in(target, &text[to..], at)?;

        Ok(format!("{}{}{following}", unmarked(&text[..from]), place.held(&self.blocks[target].state)))
    }

    fn carry(&mut self, block: &str, value: String, at: &At) -> Result<Place> {
        let key = (block.to_string(), value);
        if let Some(place) = self.carried.get(&key) {
            return Ok(place.clone());
        }
        if self.blocks[block].exit.is_empty() {
            return unsupported(at, "value that the model reads after a step that can change it");
        }
        let place = Place::new(self.routines[self.routine].slot("held", None));
        let block = &mut self.blocks[block];
        block.append(&place.write(&block.state, &key.1));
        self.carried.insert(key, place.clone());

        Ok(place)
    }
}

pub(super) fn referenced(argument: &Expr) -> Option<&str> {
    match &argument.node {
        Node::Assign(_, value) if let Node::Reference { variable, .. } = &value.node => target_variable(variable),
        _ => None,
    }
}

fn marks(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let mut position = 0;

    text.split(BLOCK_MARK).enumerate().filter_map(move |(index, part)| {
        let start = position;
        position += part.len() + BLOCK_MARK.len_utf8();
        (index % 2 == 1).then(|| (start - BLOCK_MARK.len_utf8(), part))
    })
}

fn unmarked(text: &str) -> String {
    text.split(BLOCK_MARK).step_by(2).collect()
}

fn is_name(symbol: char) -> bool {
    symbol.is_ascii_alphanumeric() || symbol == '_'
}

fn path_length(text: &str) -> usize {
    let brackets = groups(text);
    let mut length = 0;
    while let Some(symbol) = text[length..].chars().next() {
        length = match symbol {
            '.' => text[length + 1..].find(|symbol| !is_name(symbol)).map_or(text.len(), |end| length + 1 + end),
            '[' => brackets.iter().find(|(start, _)| *start == length).map_or(text.len(), |(_, end)| *end),
            _ => break,
        };
    }

    length
}

fn groups(text: &str) -> Vec<(usize, usize)> {
    let mut groups = vec![];
    let mut open = vec![];
    let (mut is_text, mut is_escaped) = (false, false);
    let mut skipped = 0;
    for (position, symbol) in text.char_indices() {
        let is_pair = position >= skipped && text[position..].starts_with(if symbol == '<' { "<<" } else { ">>" });
        match symbol {
            _ if is_escaped => is_escaped = false,
            '\\' if is_text => is_escaped = true,
            '"' => is_text = !is_text,
            _ if is_text => {}
            '(' => open.push(text[..position].trim_end_matches(is_name).len()),
            '[' | '{' => open.push(position),
            '<' if is_pair => {
                skipped = position + 2;
                open.push(position);
            }
            ')' | ']' | '}' => groups.extend(open.pop().map(|start| (start, position + 1))),
            '>' if is_pair => {
                skipped = position + 2;
                groups.extend(open.pop().map(|start| (start, position + 2)));
            }
            _ => {}
        }
    }

    groups
}
