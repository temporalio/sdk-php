#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Verdict {
    Holds,
    Violated,
    Possible,
    Undetermined,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outcome {
    pub check: String,
    pub verdict: Verdict,
    pub reasons: Vec<String>,
}

impl Outcome {
    pub fn new(check: &str, verdict: Verdict, reasons: Vec<String>) -> Self {
        Self { check: check.into(), verdict, reasons }
    }

    pub fn is(&self, check: &str, verdict: Verdict) -> bool {
        self.check == check && self.verdict == verdict
    }
}
