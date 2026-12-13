package main

import (
	"context"

	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/workflow"

	gorunner "github.com/temporalio/sdk-php/parity/Runner/go-runner"
)

type Result struct {
	Active bool     `json:"active"`
	Count  int      `json:"count"`
	Name   string   `json:"name"`
	Ratio  float64  `json:"ratio"`
	Tags   []string `json:"tags"`
}

var expected = Result{Active: true, Count: 3, Name: "temporal", Ratio: 0.5, Tags: []string{"a", "b"}}

func ResultObjectWorkflow(ctx workflow.Context) (Result, error) {
	return expected, nil
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "result-object",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: ResultObjectWorkflow, Name: "Parity_ResultObject"},
		},
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_ResultObject")
			if err != nil {
				return nil, err
			}
			var out Result
			if err := run.Get(ctx, &out); err != nil {
				return nil, err
			}
			return out, nil
		},
		Expected: expected,
	})
}
