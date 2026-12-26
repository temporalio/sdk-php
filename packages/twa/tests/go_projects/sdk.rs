pub const MODULE: &str = "\
module example.com/news

go 1.24

require go.temporal.io/sdk v1.0.0

replace go.temporal.io/sdk => ./sdk
";

pub const SDK: [(&str, &str); 3] = [
    (
        "sdk/go.mod",
        "\
module go.temporal.io/sdk

go 1.24
",
    ),
    (
        "sdk/internal/internal.go",
        "\
package internal

import \"time\"

type Context interface {
	Value(key any) any
}

type CancelFunc func()

type Future interface {
	Get(ctx Context, value any) error
}

type Selector interface {
	AddFuture(future Future, run func(f Future)) Selector
	Select(ctx Context)
}

type result struct{ ready chan struct{} }

func (r *result) Get(ctx Context, value any) error {
	<-r.ready
	return nil
}

type selector struct{ run []func() }

func (s *selector) AddFuture(future Future, run func(f Future)) Selector {
	s.run = append(s.run, func() { run(future) })
	return s
}

func (s *selector) Select(ctx Context) {
	for _, run := range s.run {
		go run()
	}
}

func ExecuteActivity(ctx Context, activity any, args ...any) Future {
	return &result{ready: make(chan struct{})}
}

func Go(ctx Context, run func(ctx Context)) { go run(ctx) }

func NewSelector(ctx Context) Selector { return &selector{} }

func Now(ctx Context) time.Time { return time.Now() }

func SideEffect(ctx Context, run func(ctx Context) any) any { return run(ctx) }

func WithCancel(ctx Context) (Context, CancelFunc) {
	return ctx, func() { _ = time.Now() }
}
",
    ),
    (
        "sdk/workflow/workflow.go",
        "\
package workflow

import (
	\"time\"

	\"go.temporal.io/sdk/internal\"
)

type (
	CancelFunc = internal.CancelFunc
	Context    = internal.Context
	Future     = internal.Future
	Selector   = internal.Selector
)

func ExecuteActivity(ctx Context, activity any, args ...any) Future {
	return internal.ExecuteActivity(ctx, activity, args...)
}

func Go(ctx Context, run func(ctx Context)) { internal.Go(ctx, run) }

func NewSelector(ctx Context) Selector { return internal.NewSelector(ctx) }

func Now(ctx Context) time.Time { return internal.Now(ctx) }

func SideEffect(ctx Context, run func(ctx Context) any) any {
	return internal.SideEffect(ctx, run)
}

func WithCancel(ctx Context) (Context, CancelFunc) { return internal.WithCancel(ctx) }
",
    ),
];
