use crate::folder::{Folder, failure, success};

const NEWSLETTER: &str = "\
package app

import \"go.temporal.io/sdk/workflow\"

func Newsletter(ctx workflow.Context, list string) error {
	subject := PickSubject()
	return workflow.ExecuteActivity(ctx, Send, list, subject).Get(ctx, nil)
}

func Send(list, subject string) error {
	return nil
}
";
const SUBJECTS: &str = "\
package app

import \"time\"

var subjects = []string{\"Our week\", \"Read this first\"}

func PickSubject() string {
	return subjects[time.Now().Day()%len(subjects)]
}
";

#[test]
fn the_subject_of_the_day_makes_the_workflow_red() {
    let folder = Folder::with(&[
        ("app/newsletter.go", NEWSLETTER),
        ("app/subjects.go", SUBJECTS),
    ]);
    let text = "\
example.com/news/app.Newsletter is red
    app/subjects.go:8 return subjects[time.Now().Day()%len(subjects)]
        in function example.com/news/app.PickSubject
        calls time.Now
            time.Now (time)
        app/newsletter.go:6 calls example.com/news/app.PickSubject

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 0 new, 0 trusted. Red lines: 1 new, 0 trusted. Outdated entries: 0.
";
    assert_eq!(folder.check(), failure(text));
}

#[test]
fn a_project_without_workflows() {
    let folder = Folder::with(&[("app/subjects.go", SUBJECTS)]);
    assert_eq!(folder.check(), success("The project has no workflows.\n"));
}
