use crate::sdk::effects::nothing;
use crate::sdk::method::Method;
use twa_ir::effect::Effect;

pub const UPSERT_MEMO: Method = Method::command("Temporal\\Workflow::upsertMemo", |_| Effect { sends: Some("UpsertMemo".into()), ..nothing() }).compares(&[]);

pub const UPSERT_SEARCH_ATTRIBUTES: Method =
    Method::command("Temporal\\Workflow::upsertSearchAttributes", |_| Effect { sends: Some("UpsertWorkflowSearchAttributes".into()), ..nothing() })
        .compares(&[]);

pub const UPSERT_TYPED_SEARCH_ATTRIBUTES: Method =
    Method::command("Temporal\\Workflow::upsertTypedSearchAttributes", |_| Effect { sends: Some("UpsertWorkflowTypedSearchAttributes".into()), ..nothing() })
        .compares(&[]);
