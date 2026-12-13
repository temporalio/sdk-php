package main

import (
	"context"

	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/workflow"

	gorunner "github.com/temporalio/sdk-php/parity/Runner/go-runner"
)

const expected = "Hello, Temporal!"

func ResultStringWorkflow(ctx workflow.Context) (string, error) {
	return expected, nil
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "result-string",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: ResultStringWorkflow, Name: "Parity_ResultString"},
		},
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_ResultString")
			if err != nil {
				return nil, err
			}
			var out string
			if err := run.Get(ctx, &out); err != nil {
				return nil, err
			}
			return out, nil
		},
		Expected: expected,
	})
}
