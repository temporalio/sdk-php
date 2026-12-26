use crate::graph::Reason;
use crate::php::callees::Callees;

#[derive(Clone, Copy)]
pub struct Magic {
    pub name: &'static str,
    pub interface: Option<&'static str>,
    always_runs: bool,
}

impl Magic {
    const fn when_present(name: &'static str) -> Self {
        Self {
            name,
            interface: None,
            always_runs: false,
        }
    }

    const fn of(interface: &'static str, name: &'static str) -> Self {
        Self {
            interface: Some(interface),
            ..Self::when_present(name)
        }
    }

    const fn always(self) -> Self {
        Self {
            always_runs: true,
            ..self
        }
    }

    pub fn of_unknown(self, reason: Reason) -> Callees {
        if self.always_runs {
            Callees::unknown(reason)
        } else {
            Callees::nothing()
        }
    }
}

pub const TO_STRING: Magic = Magic::when_present("__toString").always();
pub const TO_STRING_TO_COMPARE: Magic = Magic::when_present("__toString");
pub const CLONE: Magic = Magic::when_present("__clone");
pub const SERIALIZE: Magic = Magic::when_present("__serialize");
pub const JSON_SERIALIZE: Magic = Magic::of("JsonSerializable", "jsonSerialize");
pub const COUNT: Magic = Magic::of("Countable", "count").always();
pub const OFFSET_GET: Magic = Magic::of("ArrayAccess", "offsetGet").always();
pub const OFFSET_EXISTS: Magic = Magic::of("ArrayAccess", "offsetExists").always();
pub const OFFSET_SET: Magic = Magic::of("ArrayAccess", "offsetSet").always();
pub const OFFSET_UNSET: Magic = Magic::of("ArrayAccess", "offsetUnset").always();
pub const WALK: [Magic; 6] = [
    Magic::of("IteratorAggregate", "getIterator").always(),
    Magic::of("Iterator", "rewind"),
    Magic::of("Iterator", "valid"),
    Magic::of("Iterator", "current"),
    Magic::of("Iterator", "key"),
    Magic::of("Iterator", "next"),
];

const INTERFACES_THAT_ONLY_PROMISE: [&str; 7] = [
    "ArrayAccess",
    "Countable",
    "Iterator",
    "IteratorAggregate",
    "JsonSerializable",
    "Stringable",
    "Traversable",
];

pub fn only_promises(class: &[u8]) -> bool {
    let mut interfaces = INTERFACES_THAT_ONLY_PROMISE.iter();
    interfaces.any(|interface| class.eq_ignore_ascii_case(interface.as_bytes()))
}
