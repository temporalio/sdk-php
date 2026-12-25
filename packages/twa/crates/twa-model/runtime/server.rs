use super::form::Form::{By, Each, Fields, Members, Named, To, Value};
use super::form::{case, field, optional};
use super::layer::{Beside, Layer, Table};

pub const LIST: Layer = Layer {
    sorts: &["operation"],
    tables: &[Table { sort: "operation", column: field("operations", Named("operation")), is_sequence: false }],
    forms: &[(
        "operation",
        By(
            "kind",
            &[
                case(&["timer"], &[optional("overtakes", Members(&To("operation")))]),
                case(&["childStart"], &[field("args", Each(&To("operation")))]),
                case(&["childSignal"], &[optional("child", To("operation"))]),
                case(&["activity", "localActivity", "child", "externalCancel", "nexus", "nexusStart"], &[]),
            ],
        ),
    )],
    fields: &[field("live", Members(&To("operation"))), field("result", Value), optional("updates", Each(&Fields(&[field("result", Value)])))],
    roots: &[],
    beside: &[Beside { of: "operation", sort: "operation", operator: "Neighbours" }],
    settled: Some("ServerSettled"),
};
