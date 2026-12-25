use super::initialized::is_this;
use super::{Compiler, PROPERTY_ORIGIN};
use crate::ast::{At, Expr, Node};
use crate::types::Type;

impl<'a> Compiler<'a> {
    pub(super) fn origin(&self, expression: &Expr, kind: &Type) -> Vec<String> {
        if !kind.is_opaque() {
            return vec![];
        }
        match &expression.node {
            Node::Variable(name) => self.variables.get(name).cloned().unwrap_or_default(),
            Node::Property { owner, name, .. } if is_this(owner) => self.origins.get(&format!("{PROPERTY_ORIGIN}{name}")).cloned().unwrap_or_default(),
            _ => vec![self.source_place(&expression.at)],
        }
    }

    fn source_place(&self, at: &At) -> String {
        let file = at.file.rsplit('/').next().unwrap_or_default();
        let source = std::fs::read_to_string(self.project.directory.join(&*at.file)).unwrap_or_default();
        match source.lines().nth(at.line.saturating_sub(1) as usize).map(str::trim) {
            Some(line) => format!("`{line}` in {file}:{}", at.line),
            None => format!("{file}:{}", at.line),
        }
    }

    pub(super) fn record_origin(&mut self, key: String, origin: Vec<String>) {
        let places = self.origins.entry(key).or_default();
        for place in origin {
            if !places.contains(&place) {
                places.push(place);
            }
        }
    }
}
