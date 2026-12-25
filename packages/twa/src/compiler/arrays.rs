use super::operators::outside_the_range;
use super::{Compiler, unsupported};
use crate::ast::{At, Expr, Item, Node};
use crate::error::Result;
use crate::routine::Frame;
use crate::tla;
use crate::types::Kind;
use std::rc::Rc;

impl<'a> Compiler<'a> {
    pub(super) fn array(&mut self, items: &[Option<Item>], frame: &Rc<Frame>, at: &At) -> Result<String> {
        let keyed = items.iter().flatten().filter(|item| item.key.is_some()).count();
        if keyed != 0 && keyed != items.len() {
            return unsupported(at, "array with implicit and explicit keys");
        }
        let is_late = |item: &Item| item.key.as_ref().is_some_and(|key| matches!(key.node, Node::Variable(_)));
        let ordered: Vec<_> = items
            .iter()
            .flatten()
            .flat_map(|item| match &item.key {
                Some(key) if is_late(item) => vec![&item.value, key],
                _ => item.key.iter().chain([&item.value]).collect(),
            })
            .collect();
        let mut values = self.operands(&ordered, frame)?;
        for (index, item) in items.iter().flatten().enumerate() {
            if is_late(item) {
                values.swap(2 * index, 2 * index + 1);
            }
        }
        self.hide_static_items(items, &mut values, keyed != 0, frame)?;
        let expressions: Vec<_> = items.iter().flatten().flat_map(|item| item.key.iter().chain([&item.value])).collect();
        if keyed != 0 {
            for index in (0..values.len()).step_by(2) {
                values[index] = self.key(expressions[index], &values[index], frame)?;
            }
        }

        Ok(match keyed {
            0 => tla::sequence(values.iter().enumerate().map(|(key, value)| tla::entry(&key.to_string(), value))),
            _ => values.chunks(2).fold(tla::sequence([]), |array, pair| format!("Put({array}, {}, {})", pair[0], pair[1])),
        })
    }

    pub(crate) fn key(&self, expression: &Expr, value: &str, frame: &Rc<Frame>) -> Result<String> {
        let kind = self.types.of(expression, &frame.environment)?;

        Ok(match &expression.node {
            Node::String(text) if tla::outside_the_model(&tla::integer_key(text)).is_some() => return Err(outside_the_range(&expression.at)),
            Node::String(text) => tla::key(text),
            _ if kind.kind == Kind::Enum => return unsupported(&expression.at, "enum as an array key"),
            _ if kind.kind == Kind::Object => return unsupported(&expression.at, "object as an array key"),
            _ if kind.kind == Kind::Int && !kind.nullable => value.into(),
            _ if kind.nullable || matches!(kind.kind, Kind::Null | Kind::Mixed) => format!("Key(IF {value} = Null THEN \"\" ELSE {value})"),
            _ => format!("Key({value})"),
        })
    }
}
