use super::form::Form::{Each, Fields, Tagged, To, Value};
use super::form::{Tags, field};
use super::layer::Layer;

pub const LIST: Layer = Layer {
    sorts: &["time"],
    tables: &[],
    forms: &[(
        "value",
        Tagged(&Tags {
            cases: &[
                ("object", &[field("object", To("object"))]),
                ("promise", &[field("promise", To("promise"))]),
                ("deferred", &[field("deferred", To("promise"))]),
                ("scope", &[field("scope", To("scope"))]),
                ("time", &[field("time", To("time"))]),
                ("pc", &[field("up", To("scope")), field("vars", Each(&Value))]),
            ],
            item: &Fields(&[field("value", Value)]),
        }),
    )],
    fields: &[],
    roots: &[],
    beside: &[],
    settled: None,
};
