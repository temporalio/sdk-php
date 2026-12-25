use crate::checker::{Model as Files, after, status};
use std::collections::BTreeSet;
use std::fs;
use std::path::Path;
use twa_model::model::{Limits, Model};
use twa_model::reduction::{FILES, Fact, reduction};
use twa_model::workflow::Workflow;
use twa_php::index::Index;

const PROJECT: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/php");
const SQUARE: &str = include_str!("../../worlds/Square.tla");
const OUTCOME: &str = include_str!("../../worlds/Outcome.tla");
const BOUNDED: &str = "CONSTRAINT BeforeTheBound\nVIEW StateKey\nINVARIANT";

pub struct Case {
    pub files: Files,
    facts: Vec<Fact>,
}

pub fn model(class: &str) -> Model {
    let index = Index::open(Path::new(PROJECT), vec![]).unwrap_or_else(|error| panic!("{error}"));
    let workflow = Workflow::of(&index, &format!("Example\\Small\\{class}")).unwrap_or_else(|missing| panic!("{missing}")).unwrap();

    Model::of(&index, &workflow, Limits { operations: 8, batch: 2, messages: 1 })
}

pub fn small(class: &str, test: &str) -> Case {
    case(model(class), &format!("reduction-{class}-{test}"))
}

pub fn case(model: Model, name: &str) -> Case {
    Case { files: Files::of(name, &model.text), facts: model.checks.into_iter().filter_map(|check| check.reads).collect() }
}

pub fn started(files: Files, operation: &str) -> Case {
    let fact = |sort, numbers: &str| Fact { sort, numbers: numbers.into() };
    let starts = format!("StartsOfThisTask(s, {{\"{operation}\"}})");

    Case { files, facts: vec![fact("operation", "OpenAtTheEnd(s)"), fact("scope", "HandlersAtTheEnd(s)"), fact("operation", &starts)] }
}

impl Case {
    pub fn reduced(self) -> Self {
        self.write_lists();
        self.write("Reduction", &reduction(&self.facts));

        self
    }

    pub fn write_pass(&self) {
        self.write_lists();
        self.write("Pass", &reduction(&self.facts).replacen("MODULE Reduction", "MODULE Pass", 1));
        self.write("Square", SQUARE);
    }

    pub fn change(&self, module: &str, old: &str, new: &str) {
        let text = fs::read_to_string(self.files.folder.join(format!("{module}.tla"))).unwrap();
        assert_eq!(text.matches(old).count(), 1, "{old}");
        self.write(module, &text.replacen(old, new, 1));
    }

    pub fn square(&self) -> String {
        self.square_within("unlimited").expect("a report")
    }

    pub fn square_within(&self, seconds: &str) -> Option<String> {
        let text = format!("{BOUNDED} SameFacts\nINVARIANT SameBatches\nINVARIANT SameRuns\n");
        let report = self.files.run_within(seconds, "Square.tla", "square", &text);
        if report.is_empty() {
            return None;
        }

        Some(match status(&report) {
            "ok" => String::new(),
            "invariant" => after(&report, "\"name\":\"").split('"').next().unwrap().into(),
            _ => reason(&report).into(),
        })
    }

    pub fn outcomes(&self) -> BTreeSet<String> {
        self.write("Outcome", OUTCOME);
        let report = self.files.run_module("Outcome.tla", "outcome", &format!("{BOUNDED} PrintedOutcome\n"));
        assert_eq!(status(&report), "ok", "{report}");

        report.lines().filter(|line| line.starts_with("<<\"outcome\"")).map(String::from).collect()
    }

    pub fn verdicts(&self) -> Vec<(String, String)> {
        let text = fs::read_to_string(self.files.folder.join("Model.tla")).unwrap();
        let checks = text.lines().filter(|line| line.starts_with("Standard")).map(|line| line.split(' ').next().unwrap());

        checks.chain(["NoErrorIsAssumed"]).map(|check| (check.into(), self.files.verdict(check))).collect()
    }

    fn write_lists(&self) {
        for (name, text) in FILES {
            fs::write(self.files.folder.join(name), text).unwrap();
        }
    }

    fn write(&self, module: &str, text: &str) {
        fs::write(self.files.folder.join(format!("{module}.tla")), text).unwrap();
    }
}

fn reason(report: &str) -> &str {
    let message = after(report, "\"message\":\"");
    let reason = message.split_once("failed.\\n").map_or(message, |(_, reason)| reason);

    reason.split_once("argument was:\\n\\\"").map_or(reason, |(_, text)| text).split('\\').next().unwrap()
}
