use super::arguments::Arguments;
use super::form::invalid;
use super::{ModelOptions, OBJECT};
use crate::error::{Error, Result, nested_json};
use serde::Deserialize;

pub(super) struct UniqueKeys;

impl<'de> Deserialize<'de> for UniqueKeys {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        deserializer.deserialize_any(UniqueKeys)
    }
}

impl<'de> serde::de::Visitor<'de> for UniqueKeys {
    type Value = UniqueKeys;

    fn expecting(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("a JSON value")
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> std::result::Result<Self, A::Error> {
        let mut keys = std::collections::HashSet::new();
        while let Some(key) = map.next_key::<String>()? {
            if keys.contains(&key) {
                return Err(serde::de::Error::custom(key));
            }
            map.next_value::<UniqueKeys>()?;
            keys.insert(key);
        }
        Ok(self)
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut items: A) -> std::result::Result<Self, A::Error> {
        while items.next_element::<UniqueKeys>()?.is_some() {}
        Ok(self)
    }

    fn visit_bool<E>(self, _: bool) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_i64<E>(self, _: i64) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_u64<E>(self, _: u64) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_f64<E>(self, _: f64) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_str<E>(self, _: &str) -> std::result::Result<Self, E> {
        Ok(self)
    }

    fn visit_unit<E>(self) -> std::result::Result<Self, E> {
        Ok(self)
    }
}

impl ModelOptions {
    pub fn from_json(bytes: &[u8]) -> Result<Self> {
        if let Err(error) = serde_json::from_slice::<UniqueKeys>(bytes)
            && error.is_data()
        {
            let text = error.to_string();
            let key = text.rsplit_once(" at line ").map_or(text.as_str(), |(key, _)| key);
            return Err(Error::Project(format!("The options have the key {key} twice at line {}. Give each key once.", error.line())));
        }
        let options: Self = serde_json::from_slice(bytes).map_err(|error| {
            if error.is_data() {
                Error::Project(error.to_string())
            } else if let Some(nested) = nested_json(&error, "The options file") {
                nested
            } else {
                Error::Project(format!("Check the JSON at line {}, column {}. {OBJECT}", error.line(), error.column().max(1)))
            }
        })?;
        if matches!(&options.arguments, Arguments::Named(tuples) if tuples.is_empty()) {
            return Err(Error::Project(invalid("arguments")));
        }
        Ok(options)
    }
}
