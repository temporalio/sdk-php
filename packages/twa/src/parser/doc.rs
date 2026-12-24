use super::Lowering;
use crate::ast::Hint;
use mago_span::HasSpan;
use mago_syntax::cst::{self};

impl Lowering<'_> {
    pub(super) fn doc(&self, node: &impl HasSpan) -> Vec<(String, String)> {
        let Some(block) = mago_syntax::comments::docblock::get_docblock_before_position(self.trivia, node.span().start.offset) else {
            return vec![];
        };
        let Ok(block) = std::str::from_utf8(block.value) else {
            return vec![];
        };
        let lines = block
            .lines()
            .map(|line| line.trim().trim_start_matches("/**").trim_end_matches("*/").trim_start_matches('*').trim().to_string())
            .collect::<Vec<_>>();
        lines
            .into_iter()
            .filter(|line| line.starts_with('@'))
            .map(|line| match line.split_once(char::is_whitespace) {
                Some((tag, rest)) => (tag.to_string(), rest.trim().to_string()),
                None => (line, String::new()),
            })
            .collect()
    }

    pub(super) fn promoted_doc(&self, source: &cst::FunctionLikeParameter, method_doc: &[(String, String)], name: &str) -> Option<Hint> {
        let own = self.doc(source).into_iter().find(|(tag, _)| tag == "@var").and_then(|(_, rest)| self.doc_type(&rest, &[]).map(|(hint, _)| hint));
        let documented = || {
            method_doc.iter().filter(|(tag, _)| tag == "@param").find_map(|(_, rest)| {
                let (hint, rest) = self.doc_type(rest, &[])?;
                (rest.split_whitespace().next() == Some(&format!("${name}"))).then_some(hint)
            })
        };

        own.or_else(documented)
    }

    pub(super) fn doc_methods(&self, class: &cst::Class) -> Vec<(String, Hint)> {
        let mut result = vec![];
        for (_, rest) in self.doc(class).into_iter().filter(|(tag, _)| tag == "@method") {
            let rest = rest.strip_prefix("static ").unwrap_or(&rest);
            if let Some((hint, rest)) = self.doc_type(rest, &[])
                && let Some(name) = rest.trim().split('(').next().filter(|name| !name.is_empty() && !name.contains(char::is_whitespace))
            {
                result.push((name.to_string(), hint));
            }
        }

        result
    }

    pub(super) fn doc_type<'t>(&self, source: &'t str, templates: &[String]) -> Option<(Hint, &'t str)> {
        let mut depth = 0;
        let end = source
            .char_indices()
            .find(|(_, char)| {
                match char {
                    '<' | '(' | '{' => depth += 1,
                    '>' | ')' | '}' => depth -= 1,
                    _ => {}
                }
                depth == 0 && char.is_whitespace()
            })
            .map_or(source.len(), |(index, _)| index);
        let hint = self.doc_hint(&source[..end], templates)?;

        Some((hint, &source[end..]))
    }

    fn doc_hint(&self, source: &str, templates: &[String]) -> Option<Hint> {
        if let Some((_, then)) = source.strip_prefix('(').and_then(|condition| condition.strip_suffix(')')).and_then(|condition| condition.split_once('?')) {
            return self.doc_hint(split_top(then, ':')[0].trim(), templates);
        }
        if let parts = split_top(source, '&')
            && parts.len() > 1
        {
            return parts.into_iter().map(|part| self.doc_hint(part.trim(), templates)).collect::<Option<_>>().map(Hint::Union);
        }
        let mut members = vec![];
        let mut is_nullable = false;
        for member in split_top(source, '|') {
            let member = member.trim();
            let (member, nullable) = member.strip_prefix('?').map_or((member, false), |inner| (inner, true));
            is_nullable |= nullable;
            let hint = if let Some(inner) = member.strip_suffix("[]") {
                Hint::Generic("array".into(), vec![self.doc_hint(inner, templates)?])
            } else if let Some((name, arguments)) = member.strip_suffix('>').and_then(|member| member.split_once('<')) {
                let arguments = split_top(arguments, ',').into_iter().map(|argument| self.doc_hint(argument.trim(), templates)).collect::<Option<Vec<_>>>()?;
                Hint::Generic(self.doc_name(name, templates), arguments)
            } else if let Some(fields) = member.strip_prefix("array{").and_then(|member| member.strip_suffix('}')) {
                Hint::Shape(self.doc_fields(fields, templates)?)
            } else if member.is_empty() || member.contains(['(', '{', '$', '\'']) && !member.starts_with('\\') {
                return None;
            } else {
                Hint::Name(self.doc_name(member, templates))
            };
            match hint {
                Hint::Name(name) if name == "null" => is_nullable = true,
                other => members.push(other),
            }
        }
        let joined = match members.len() {
            0 => return None,
            1 => members.remove(0),
            _ => Hint::Union(members),
        };

        Some(if is_nullable { Hint::Nullable(Box::new(joined)) } else { joined })
    }

    fn doc_name(&self, name: &str, templates: &[String]) -> String {
        const KEYWORDS: [&str; 20] = [
            "int",
            "string",
            "bool",
            "float",
            "array",
            "mixed",
            "null",
            "void",
            "object",
            "self",
            "static",
            "true",
            "false",
            "callable",
            "iterable",
            "list",
            "class-string",
            "non-empty-string",
            "non-empty-array",
            "positive-int",
        ];
        if KEYWORDS.contains(&name.to_ascii_lowercase().as_str()) {
            return name.to_ascii_lowercase();
        }
        if templates.iter().any(|template| template == name) {
            return name.to_string();
        }
        if let Some(name) = name.strip_prefix('\\') {
            return name.to_string();
        }
        let imports = self.imports.borrow();
        let (first, rest) = name.split_once('\\').map_or((name, None), |(first, rest)| (first, Some(rest)));
        match (imports.1.get(&first.to_ascii_lowercase()), rest) {
            (Some(imported), Some(rest)) => format!("{imported}\\{rest}"),
            (Some(imported), None) => imported.clone(),
            _ if imports.0.is_empty() => name.to_string(),
            _ => format!("{}\\{name}", imports.0),
        }
    }

    fn doc_fields(&self, source: &str, templates: &[String]) -> Option<Vec<(String, Hint)>> {
        let fields = split_top(source, ',').into_iter().map(str::trim).filter(|field| !field.is_empty());

        fields
            .enumerate()
            .map(|(position, field)| {
                let (key, hint) = match split_top(field, ':')[..] {
                    [hint] => (position.to_string(), hint),
                    [key, ..] => (key.trim_end_matches('?').trim_matches(['\'', '"']).to_string(), &field[key.len() + 1..]),
                    [] => return None,
                };
                Some((key, self.doc_hint(hint.trim(), templates)?))
            })
            .collect()
    }
}

fn split_top(source: &str, separator: char) -> Vec<&str> {
    let mut parts = vec![];
    let (mut depth, mut start) = (0, 0);
    for (index, char) in source.char_indices() {
        match char {
            '<' | '(' | '{' => depth += 1,
            '>' | ')' | '}' => depth -= 1,
            _ if char == separator && depth == 0 => {
                parts.push(&source[start..index]);
                start = index + 1;
            }
            _ => {}
        }
    }
    parts.push(&source[start..]);

    parts
}

pub(super) fn class_template(hint: &Hint) -> Option<&str> {
    match hint {
        Hint::Nullable(inner) => class_template(inner),
        Hint::Union(members) => members.iter().find_map(class_template),
        Hint::Generic(kind, arguments) if kind == "class-string" => match arguments.as_slice() {
            [Hint::Name(template)] => Some(template),
            _ => None,
        },
        _ => None,
    }
}
