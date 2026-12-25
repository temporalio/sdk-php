use super::language::Language;
use super::table::Values;
use crate::value::{Origin, Source, Value};

impl<L: Language> Values<'_, L> {
    pub(super) fn cut(&mut self, value: &Value, source: Source) -> Value {
        self.cut_at(value, source.into())
    }

    fn cut_at(&mut self, value: &Value, origin: Origin) -> Value {
        self.links.add(&origin, &value.origins);
        let content = match value.content.array() {
            Some(shape) => {
                let shape = shape.map(&mut |key, item| self.cut_at(item, origin.part(key)));

                value.content.clone().with_shape(shape)
            }
            None => value.content.clone(),
        };

        Value { origins: origin.into(), ..Value::new(content) }
    }
}
