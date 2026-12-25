use super::form::Form::{By, Each, Exact, Fields, Last, Members, Named, To, Value};
use super::form::{Form, case, field, optional};
use super::layer::{Beside, Layer, Table};

const VALUE: Form = Value;
const VALUES: Form = Each(&VALUE);
const CLOSURES: Form = Each(&Fields(&[field("closure", VALUE)]));

pub const LIST: Layer = Layer {
    sorts: &["scope", "promise", "object", "group"],
    tables: &[
        Table { sort: "scope", column: field("scopes", Named("scope")), is_sequence: true },
        Table { sort: "promise", column: field("promises", Named("promise")), is_sequence: true },
        Table { sort: "promise", column: optional("cancellers", Named("canceller")), is_sequence: false },
        Table { sort: "object", column: field("heap", Named("object")), is_sequence: true },
        Table { sort: "operation", column: field("requests", To("promise")), is_sequence: false },
    ],
    forms: &[
        (
            "scope",
            Fields(&[
                field("parent", To("scope")),
                field("promise", To("promise")),
                field("up", To("scope")),
                field("vars", VALUES),
                field("error", VALUE),
                field("cancelReason", VALUE),
                field("onCancel", Each(&Named("hook"))),
            ]),
        ),
        (
            "promise",
            By(
                "status",
                &[
                    case(&["pending"], &[field("scope", To("scope")), field("value", VALUE), field("slots", VALUES), field("then", Each(&Named("callback")))]),
                    case(&["fulfilled", "rejected"], &[field("scope", To("scope")), field("value", VALUE)]),
                ],
            ),
        ),
        ("canceller", Fields(&[field("targets", Each(&To("promise"))), field("parent", To("promise"))])),
        ("object", Exact(&[field("id", To("operation")), field("execution", To("promise")), field("result", To("promise"))], &VALUES)),
        (
            "hook",
            By(
                "on",
                &[
                    case(&["scope"], &[field("id", To("scope"))]),
                    case(&["await"], &[field("id", To("promise"))]),
                    case(&["request", "abandon"], &[field("id", To("operation"))]),
                    case(&["handler"], &[field("handler", VALUE)]),
                ],
            ),
        ),
        (
            "callback",
            By(
                "on",
                &[
                    case(&["resume", "updated"], &[field("scope", To("scope"))]),
                    case(&["cleanup"], &[field("scope", To("scope")), field("hook", Named("hook"))]),
                    case(&["loop"], &[field("promise", To("promise")), field("scope", To("scope"))]),
                    case(&["forward", "unknown", "collect"], &[field("promise", To("promise"))]),
                    case(&["keep"], &[field("promise", To("promise")), field("value", VALUE)]),
                    case(&["race", "some"], &[field("promise", To("promise")), field("links", Each(&To("promise")))]),
                    case(&["started"], &[field("promise", To("promise")), field("result", To("promise"))]),
                    case(&["nexus"], &[field("promise", To("promise")), field("result", To("promise")), field("start", To("promise"))]),
                    case(&["group"], &[field("promise", To("promise")), field("group", To("group"))]),
                    case(&["timeout"], &[field("promise", To("promise")), field("scope", To("scope")), field("timer", To("operation"))]),
                    case(&["signal"], &[field("promise", To("promise")), field("scope", To("scope")), field("stub", To("object"))]),
                    case(&["then"], &[field("promise", To("promise")), field("scope", To("scope")), field("success", VALUE), field("failure", VALUE)]),
                    case(
                        &["reduce", "reduced"],
                        &[
                            field("promise", To("promise")),
                            field("scope", To("scope")),
                            field("promises", Each(&To("promise"))),
                            field("carry", VALUE),
                            field("reducer", VALUE),
                        ],
                    ),
                    case(&["complete"], &[]),
                ],
            ),
        ),
        (
            "entry",
            By(
                "do",
                &[
                    case(&["resume"], &[field("target", To("scope")), field("value", VALUE)]),
                    case(&["settle"], &[field("target", To("promise")), field("scope", To("scope")), field("value", VALUE)]),
                    case(&["start"], &[]),
                ],
            ),
        ),
        ("handler", Fields(&[field("handlers", CLOSURES), field("validators", CLOSURES)])),
        (
            "registry",
            Fields(&[
                field("signals", Each(&Named("handler"))),
                field("updates", Each(&Named("handler"))),
                field("queries", VALUES),
                field("dynamicSignal", Named("handler")),
                field("dynamicUpdate", Named("handler")),
                field("dynamicQuery", VALUE),
            ]),
        ),
    ],
    fields: &[
        field("nextId", Last("operation")),
        field("time", Last("time")),
        field("groups", Last("group")),
        field("loop", Each(&Each(&Named("entry")))),
        field("awaits", Each(&Fields(&[field("group", To("group")), field("closure", VALUE), field("promise", To("promise"))]))),
        field("phpError", VALUE),
        optional("abandoned", Fields(&[field("scopes", Members(&To("scope")))])),
        optional("registry", Named("registry")),
    ],
    roots: &[("scope", "ActiveScopes"), ("object", "FirstObjects")],
    beside: &[Beside { of: "promise", sort: "scope", operator: "ScopesOf" }],
    settled: Some("SchedulerSettled"),
};
