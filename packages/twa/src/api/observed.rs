use crate::api::failures::{CLASSES, Kind, NAMESPACE};
use crate::api::given::Given;
use serde_json::Value;

const HANDLER: &str = "HandlerException";
const TIMEOUTS: [&str; 4] = ["TIMEOUT_TYPE_START_TO_CLOSE", "TIMEOUT_TYPE_SCHEDULE_TO_START", "TIMEOUT_TYPE_SCHEDULE_TO_CLOSE", "TIMEOUT_TYPE_HEARTBEAT"];

#[derive(Clone, Default)]
pub struct Observed {
    pub class: String,
    pub message: String,
    pub previous: Option<Box<Self>>,
    pub is_lost: bool,
    name: Option<String>,
    timeout: Option<i64>,
    non_retryable: Option<bool>,
}

impl Observed {
    pub fn new(class: &str, failure: &Value, previous: Option<Self>) -> Self {
        let application = &failure["applicationFailureInfo"];
        let is_final = |info: &Value| info.is_object().then(|| info["nonRetryable"] == true);
        let timeout = failure["timeoutFailureInfo"]["timeoutType"].as_str();

        Self {
            class: class.into(),
            message: failure["message"].as_str().unwrap_or_default().into(),
            previous: previous.map(Box::new),
            is_lost: false,
            name: application.is_object().then(|| application["type"].as_str().unwrap_or_default().into()),
            timeout: timeout.and_then(|name| TIMEOUTS.iter().position(|known| *known == name)).map(|index| index as i64 + 1),
            non_retryable: is_final(application).or_else(|| is_final(&failure["serverFailureInfo"])),
        }
    }

    pub fn is_listed(&self, given: &Given) -> bool {
        given.names(&self.class) && given.has_message(&self.class, &self.message) && (self.name.is_none() || given.kind.is_none() || given.kind == self.name)
    }

    pub fn has_kind(&self, kind: &Kind) -> bool {
        self.class == kind.class && self.timeout == kind.timeout && self.non_retryable == kind.non_retryable
    }

    pub fn kind(&self) -> Kind {
        let names = CLASSES.iter().filter_map(|class| class.strip_prefix(NAMESPACE)).chain([HANDLER]);

        Kind {
            class: names.into_iter().find(|name| *name == self.class).unwrap_or_default(),
            timeout: self.timeout,
            non_retryable: self.non_retryable,
            previous: self.previous.as_ref().map(|cause| Box::new(cause.kind())),
            ..Kind::default()
        }
    }
}
