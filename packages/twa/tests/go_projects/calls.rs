use crate::folder::{Folder, failure, success};

const CLEAN: &str = "\
package app

import (
	\"context\"
	\"fmt\"
	\"math/rand\"
	\"time\"

	\"go.temporal.io/sdk/workflow\"
)

func Order(ctx workflow.Context, id string) error {
	ctx, cancel := workflow.WithCancel(ctx)
	defer cancel()
	key := workflow.SideEffect(ctx, func(ctx workflow.Context) any { return rand.Int() })
	started := workflow.Now(ctx)
	selector := workflow.NewSelector(ctx)
	selector.AddFuture(workflow.ExecuteActivity(ctx, Charge, id, key), func(f workflow.Future) {
		started = started.Add(time.Minute)
	})
	selector.Select(ctx)
	workflow.Go(ctx, func(ctx workflow.Context) { started = workflow.Now(ctx) })
	if started.IsZero() {
		return fmt.Errorf(\"order %s has no start\", id)
	}
	return nil
}

func Charge(ctx context.Context, id string, key any) error {
	time.Sleep(time.Second)
	return nil
}
";

const RED: &str = "\
package app

import (
	\"time\"

	\"go.temporal.io/sdk/workflow\"
)

type Clock interface{ Now() time.Time }

type System struct{}

func (System) Now() time.Time { return time.Now() }

type Fixed struct{ at time.Time }

func (f Fixed) Now() time.Time { return f.at }

func Report(ctx workflow.Context, clock Clock, names map[string]int) error {
	done := make(chan bool)
	go func() { done <- true }()
	<-done
	for name := range names {
		workflow.ExecuteActivity(ctx, Tell, name)
	}
	_ = clock.Now()
	workflow.Go(ctx, func(ctx workflow.Context) { time.Sleep(1) })
	//workflowcheck:ignore
	_ = time.Now()
	return nil
}

func Tell(name string) error { return nil }
";

#[test]
fn the_functions_of_the_sdk_make_no_line() {
    let folder = Folder::with(&[("app/order.go", CLEAN)]);
    assert_eq!(
        folder.check(),
        success(
            "Workflows: 1. Root functions: 0 red, 0 undecided, 1 green. Undecided lines: 0 new, 0 trusted. Red lines: 0 new, 0 trusted. Outdated entries: 0.\n"
        )
    );
}

const RED_ANSWER: &str = "\
example.com/news/app.Report is red
    app/report.go:21 go func() { done <- true }()
        calls go statement
            go statement (the Go scheduler)
    app/report.go:22 <-done
        calls channel receive
            channel receive (the Go scheduler)
    app/report.go:23 for name := range names {
        calls map range
            map range (random order)
    app/report.go:21 go func() { done <- true }()
        in function {closure:example.com/news/app.Report}
        calls channel send
            channel send (the Go scheduler)
        app/report.go:21 calls {closure:example.com/news/app.Report:21}
    app/report.go:27 workflow.Go(ctx, func(ctx workflow.Context) { time.Sleep(1) })
        in function {closure:example.com/news/app.Report}
        calls time.Sleep
            time.Sleep (waiting)
        app/report.go:27 calls go.temporal.io/sdk/workflow.Go
        go.temporal.io/sdk/workflow/workflow.go:20 calls {closure:example.com/news/app.Report:27}
    and has undecided lines
    app/report.go:26 _ = clock.Now()
        calls (example.com/news/app.Clock).Now
            (example.com/news/app.System).Now
        app/report.go:26 calls (example.com/news/app.System).Now, 1 of 2
        app/report.go:13 calls time.Now (time)

Workflows: 1. Root functions: 1 red, 0 undecided, 0 green. Undecided lines: 1 new, 0 trusted. Red lines: 5 new, 0 trusted. Outdated entries: 0.
";

#[test]
fn each_construct_has_its_line() {
    let folder = Folder::with(&[("app/report.go", RED)]);
    assert_eq!(folder.check(), failure(RED_ANSWER));
}
