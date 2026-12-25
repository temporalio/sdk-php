use super::value::parsed;
use serde_json::Value;

pub struct Trace {
    steps: Vec<Step>,
    cycle: usize,
}

pub struct Step {
    pub events: Vec<Value>,
    pub state: Value,
}

impl Trace {
    pub fn of(report: &str) -> Self {
        let report: Value = serde_json::from_str(report).unwrap_or_default();
        let text = |step: &Value, name: &str| step["state"][name].as_str().map_or(Value::Null, parsed);
        let step = |step: &Value| Step { events: text(step, "batch").as_array().cloned().unwrap_or_default(), state: text(step, "state") };

        let steps: Vec<_> = report["trace"].as_array().into_iter().flatten().map(step).collect();
        let cycle = report["loopTo"].as_u64().and_then(|first| usize::try_from(first).ok()).unwrap_or(steps.len());

        Self { steps, cycle }
    }

    pub fn steps(&self) -> &[Step] {
        &self.steps
    }

    pub fn cycle(&self) -> &[Step] {
        self.steps.get(self.cycle..).unwrap_or_default()
    }

    pub fn last(&self, field: &str) -> Option<&Value> {
        self.steps.last().map(|step| &step.state[field]).filter(|value| !value.is_null())
    }
}
