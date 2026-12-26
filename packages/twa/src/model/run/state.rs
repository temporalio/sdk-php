use serde::Deserialize;
use serde::de::{DeserializeOwned, Deserializer, Error};

#[derive(Debug, Deserialize)]
pub struct Verdict {
    pub status: String,
    pub name: Option<String>,
    pub message: Option<String>,
    #[serde(default)]
    pub trace: Vec<Moment>,
}

#[derive(Debug, Deserialize)]
pub struct Moment {
    pub action: Option<String>,
    pub state: State,
}

#[derive(Debug, Deserialize)]
pub struct State {
    #[serde(deserialize_with = "value")]
    pub at: Vec<usize>,
    #[serde(deserialize_with = "value")]
    pub turn: usize,
    #[serde(deserialize_with = "value")]
    pub cancelled: Vec<usize>,
    #[serde(deserialize_with = "value")]
    pub interrupted: Vec<usize>,
    #[serde(deserialize_with = "value")]
    pub open: Vec<usize>,
    #[serde(deserialize_with = "value")]
    pub seen: Vec<bool>,
    #[serde(deserialize_with = "value")]
    pub done: Vec<bool>,
    #[serde(deserialize_with = "value")]
    pub failed: Vec<String>,
}

fn value<'d, D: Deserializer<'d>, T: DeserializeOwned>(deserializer: D) -> Result<T, D::Error> {
    let text = String::deserialize(deserializer)?;
    let json = [
        ("<<", "["),
        (">>", "]"),
        ("{", "["),
        ("}", "]"),
        ("TRUE", "true"),
        ("FALSE", "false"),
    ];
    let json = json
        .iter()
        .fold(text, |text, (tla, json)| text.replace(tla, json));
    serde_json::from_str(&json).map_err(D::Error::custom)
}
