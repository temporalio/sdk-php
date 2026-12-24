use super::{Method, Unit};
use crate::api::info;

pub const UPSERT_MEMO: Unit = Unit {
    method: Method {
        name: "upsertMemo",
        model: "Sends a command with no answer. `Workflow::getInfo()->memo` gives the last value.",
        sends: true,
        needs_yield: false,
        result: |_, _, _| Ok(info::upsert_memo_type()),
    },
    translate: |compiler, call, _, frame| info::upsert_memo(compiler, call.arguments, frame, call.at),
};

pub const UPSERT_SEARCH_ATTRIBUTES: Unit = Unit {
    method: Method {
        name: "upsertSearchAttributes",
        model: "Sends a command with no answer. `Workflow::getInfo()->searchAttributes` gives the last value.",
        sends: true,
        needs_yield: false,
        result: |_, _, _| Ok(info::upsert_search_attributes_type()),
    },
    translate: |compiler, call, _, frame| info::upsert_search_attributes(compiler, call.arguments, frame, call.at),
};

pub const UPSERT_TYPED_SEARCH_ATTRIBUTES: Unit = Unit {
    method: Method {
        name: "upsertTypedSearchAttributes",
        model: "Sends a command with no answer. `Workflow::getInfo()->typedSearchAttributes` gives the last value.",
        sends: true,
        needs_yield: false,
        result: |_, _, _| Ok(info::upsert_typed_search_attributes_type()),
    },
    translate: |compiler, call, _, frame| info::upsert_typed_search_attributes(compiler, call.arguments, frame, call.at),
};
