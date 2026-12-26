use crate::folder::{Folder, success};
use std::fs;
use twa::baseline::FILE;
use twa::run::run;

const WORKFLOW: (&str, &str) = (
    "app/order.go",
    "\
package app

import (
	\"time\"

	\"go.temporal.io/sdk/workflow\"
)

type Desk struct{ clock func() time.Time }

func Order(ctx workflow.Context, desk Desk) error {
	workflow.Go(ctx, func(ctx workflow.Context) {
		_ = desk.clock()
	})
	return nil
}
",
);

const ANSWER: &str = "Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 1 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.\n";

const BASELINE: &str = "\
[[trusted]]
file = \"app/order.go\"
function = \"{closure:example.com/news/app.Order}\"
line = \"_ = desk.clock()\"
calls = \"desk.clock\"
possible = [\"the function comes from a field\"]
count = 1
";

#[test]
fn a_baseline_trusts_the_undecided_lines() {
    let folder = Folder::with(&[WORKFLOW]);
    let answer = run(folder.path(), true).expect("an answer");
    assert_eq!(answer, success(ANSWER));
    let baseline = fs::read_to_string(folder.path().join(FILE)).expect("a baseline");
    assert_eq!(baseline, BASELINE);
    assert_eq!(folder.check(), answer);
    let (name, text) = WORKFLOW;
    folder.write(name, &text.replace("package app\n", "package app\n\n\n"));
    assert_eq!(folder.check(), answer);
}
