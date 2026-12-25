use super::{Check, Kind};

pub const DATA: &str = "data";
pub const FAILURE: &str = "failure";
pub const EXCEPTION: &str = "exception";
pub const TEXT: &str = "text";
pub const CLAIM: &str = "claim";
pub const COUNT: &str = "count";

impl Check {
    pub fn definition(&self) -> &str {
        self.definition.as_deref().unwrap_or(&self.name)
    }

    pub fn permits(&self, kind: &str) -> bool {
        kind == COUNT || self.kind == Kind::Reaches && [FAILURE, TEXT, CLAIM].contains(&kind)
    }

    pub fn needs_known_waits(&self) -> bool {
        self.kind != Kind::Reaches
    }

    pub fn without_assumptions(&self) -> Self {
        let kinds: Vec<_> = [DATA, FAILURE, EXCEPTION, TEXT, CLAIM].into_iter().filter(|kind| !self.permits(kind)).map(|kind| format!("\"{kind}\"")).collect();
        let assumes = format!("state.guessed \\cap {{{}}} /= {{}}", kinds.join(", "));
        let assumes = if self.needs_known_waits() { format!("{assumes} \\/ state.assumed.wait /= \"\"") } else { assumes };
        let assumes = if self.kind == Kind::Ends { format!("<>({assumes})") } else { assumes };

        Self {
            name: format!("Certain{}", self.name),
            definition: Some(format!("Certain{}", self.definition())),
            formula: format!("{assumes} \\/ ({})", self.formula),
            ..self.clone()
        }
    }
}
