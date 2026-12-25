use crate::api::failures::timeout_number;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

pub const APPLICATION_FAILURE: &str = "ApplicationFailure";
pub const CHILD_EXISTS: &str = "child workflow execution already started";

#[derive(Clone, Debug, Default, Deserialize, PartialEq, Serialize)]
#[serde(from = "Form", into = "Form")]
pub struct Given {
    pub class: Option<String>,
    pub message: Option<String>,
    pub kind: Option<String>,
    pub non_retryable: Option<bool>,
}

#[derive(Deserialize, Serialize)]
#[serde(untagged)]
enum Form {
    Message(String),
    Fields(Fields),
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
struct Fields {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    class: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    message: Option<String>,
    #[serde(default, rename = "type", skip_serializing_if = "Option::is_none")]
    kind: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    non_retryable: Option<bool>,
}

impl From<Form> for Given {
    fn from(form: Form) -> Self {
        match form {
            Form::Message(message) => Self { message: Some(message), ..Self::default() },
            Form::Fields(Fields { class, message, kind, non_retryable }) => Self { class, message, kind, non_retryable },
        }
    }
}

impl From<Given> for Form {
    fn from(given: Given) -> Self {
        match given {
            Given { class: None, message: Some(message), kind: None, non_retryable: None } => Self::Message(message),
            Given { class, message, kind, non_retryable } => Self::Fields(Fields { class, message, kind, non_retryable }),
        }
    }
}

impl Given {
    pub fn text(&self) -> String {
        serde_json::to_string(self).unwrap_or_default()
    }

    pub fn is_open(&self) -> bool {
        *self == Self::default()
    }

    pub fn is_a_failed_start(&self) -> bool {
        self.names(APPLICATION_FAILURE) && self.message.as_deref() == Some(CHILD_EXISTS)
    }

    pub fn names(&self, class: &str) -> bool {
        self.class.as_deref().is_none_or(|given| given == class)
    }

    pub fn has_message(&self, class: &str, message: &str) -> bool {
        let is_kept = self.class.is_some() || class == APPLICATION_FAILURE;

        self.message.as_deref().filter(|_| is_kept).is_none_or(|given| given == message)
    }

    pub fn label(&self) -> String {
        match (&self.message, serde_json::to_value(self)) {
            (Some(message), Ok(Value::String(_))) => message.clone(),
            _ => self.text(),
        }
    }

    pub fn is_valid(value: &Value) -> bool {
        serde_json::from_value::<Self>(value.clone()).is_ok()
    }

    pub fn error(&self) -> Value {
        let mut error = json!({
            "class": self.class.as_deref().unwrap_or(APPLICATION_FAILURE),
            "message": self.message.as_deref().unwrap_or_default(),
            "previous": null,
        });
        if self.class.as_deref() == Some("TimeoutFailure") {
            error["timeoutType"] = json!(self.kind.as_deref().map_or(1, timeout_number));
        } else if let Some(kind) = &self.kind {
            error["type"] = json!(kind);
        }
        if let Some(non_retryable) = self.non_retryable {
            error["nonRetryable"] = json!(non_retryable);
        }

        error
    }
}
