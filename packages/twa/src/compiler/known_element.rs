use super::assign::{Key, Target};
use super::{Compiler, NULL, OPAQUE};
use crate::ast::{Argument, At, Expr, Item, Node};
use crate::error::Result;
use crate::routine::{Frame, Place};
use crate::tla;
use crate::types::{Kind, Type};
use std::rc::Rc;

const PUSH: &str = "KnownPush(";
const UNKNOWN_PUSH: &str = "UnknownPush(";

impl Compiler<'_> {
    pub(super) fn known_element(&mut self, array: &Expr, key: &Expr, frame: &Rc<Frame>) -> Option<String> {
        let array = self.normal_value(array, frame)?;
        let key = self.attempt(frame, &mut |compiler| compiler.plain_key(key, frame))?;

        element(&array, &key)
    }

    pub(super) fn known_count(&mut self, arguments: &[Argument], frame: &Rc<Frame>) -> Option<String> {
        let [array] = arguments else { return None };

        Some(format!("KnownCount({})", self.normal_value(&array.value, frame)?))
    }

    pub(super) fn known_operand(&mut self, expression: &Expr, frame: &Rc<Frame>) -> Option<String> {
        let kind = self.types.of(expression, &frame.environment).ok()?;

        self.normal_value(expression, frame).filter(|_| kind.kind == Kind::Opaque || kind.kind == Kind::Enum || kind.is_known_data() || kind.is_opaque())
    }

    pub(super) fn listed_element(&mut self, source: &Place, key: Option<&Expr>, position: usize, frame: &Rc<Frame>) -> String {
        let key = match key {
            Some(key) => self.attempt(frame, &mut |compiler| compiler.plain_key(key, frame)),
            None => Some(position.to_string()),
        };

        key.and_then(|key| element(&self.load(source), &key)).unwrap_or(OPAQUE.into())
    }

    pub(super) fn changed_array(&mut self, container: &Target, key: &Key, value: &str, kind: &Type, frame: &Rc<Frame>) -> String {
        if self.pure {
            return OPAQUE.into();
        }
        let value = if kind.is_static() && value == NULL { OPAQUE } else { value };
        let written = self.attempt(frame, &mut |compiler| {
            let array = compiler.known_target(container, frame)?;
            Ok(match compiler.plain_key_of(key, frame)? {
                _ if array == OPAQUE => array,
                Some(key) => format!("KnownPut({array}, {key}, {value})"),
                None => format!("{PUSH}{array}, {value})"),
            })
        });

        written.unwrap_or(OPAQUE.into())
    }

    pub(super) fn known_items(&mut self, array: &str, frame: &Rc<Frame>, at: &At) -> Result<Option<(Place, Place)>> {
        if array == OPAQUE {
            return Ok(None);
        }
        let (items, index) = (self.slot(frame, "items"), self.slot(frame, "index"));
        self.store(&items, array, at)?;
        self.store(&index, "1", at)?;

        Ok(Some((items, index)))
    }

    pub(super) fn hide_static_items(&self, items: &[Option<Item>], values: &mut [String], is_keyed: bool, frame: &Rc<Frame>) -> Result<()> {
        if !self.has_unknown(items.iter().flatten().map(|item| &item.value), frame)? {
            return Ok(());
        }
        for (index, item) in items.iter().flatten().enumerate() {
            let value = &mut values[if is_keyed { 2 * index + 1 } else { index }];
            if value == NULL && self.types.of(&item.value, &frame.environment)?.is_static() {
                *value = OPAQUE.into();
            }
        }

        Ok(())
    }

    pub fn forget_next_keys(&mut self) {
        if self.shortened.is_none() {
            return;
        }
        for block in self.blocks.values_mut() {
            block.steps.iter_mut().chain(block.exit.iter_mut().map(|(_, value)| value)).for_each(|text| *text = text.replace(PUSH, UNKNOWN_PUSH));
        }
    }

    fn known_target(&mut self, target: &Target, frame: &Rc<Frame>) -> Result<String> {
        match target {
            Target::Plain(expression) => self.quiet(expression, frame),
            Target::Element(_, container, key) => {
                let array = self.known_target(container, frame)?;
                let key = self.plain_key_of(key, frame)?;
                Ok(key.map_or(Some(NULL.into()), |key| element(&array, &key)).unwrap_or(OPAQUE.into()))
            }
        }
    }

    fn plain_key_of(&mut self, key: &Key, frame: &Rc<Frame>) -> Result<Option<String>> {
        match key {
            Key::Next => Ok(None),
            Key::Late(expression) => self.plain_key(expression, frame).map(Some),
            Key::Early(_, place) => Ok(Some(self.load(place))),
        }
    }

    fn plain_key(&mut self, key: &Expr, frame: &Rc<Frame>) -> Result<String> {
        match &key.node {
            Node::String(text) => {
                self.key(key, text, frame)?;
                Ok(tla::key(text))
            }
            _ => self.expression(key, frame),
        }
    }
}

fn element(array: &str, key: &str) -> Option<String> {
    (array != OPAQUE && key != OPAQUE).then(|| format!("KnownElement({array}, {key})"))
}
