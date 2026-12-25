use crate::sdk::effects::nothing;
use crate::sdk::given::Given;
use crate::sdk::method::{Form, Method};
use twa_ir::effect::Effect;

pub const UPSERT_MEMO: Method = Method::new(
    "Temporal\\Workflow::upsertMemo",
    |_| Effect { sends: Some("UpsertMemo".into()), ..nothing() },
    Form::Command(|given| upsert("UpsertMemo", given)),
)
.compares(&[]);

pub const UPSERT_SEARCH_ATTRIBUTES: Method = Method::new(
    "Temporal\\Workflow::upsertSearchAttributes",
    |_| Effect { sends: Some("UpsertWorkflowSearchAttributes".into()), ..nothing() },
    Form::Command(|given| upsert("UpsertWorkflowSearchAttributes", given)),
)
.compares(&[]);

pub const UPSERT_TYPED_SEARCH_ATTRIBUTES: Method = Method::new(
    "Temporal\\Workflow::upsertTypedSearchAttributes",
    |_| Effect { sends: Some("UpsertWorkflowTypedSearchAttributes".into()), ..nothing() },
    Form::Command(|given| upsert("UpsertWorkflowTypedSearchAttributes", given)),
)
.compares(&[]);

fn upsert(command: &str, given: &Given) -> String {
    format!("[call |-> \"upsert\", command |-> \"{command}\", sends |-> {} /= <<>>]", given.operand(0))
}
