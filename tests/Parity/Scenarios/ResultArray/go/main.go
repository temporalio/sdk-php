package main

import (
	"context"

	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/workflow"

	gorunner "github.com/temporalio/sdk-php/parity/Runner/go-runner"
)

func ResultArrayWorkflow(ctx workflow.Context) ([]any, error) {
	return []any{1, "two", true}, nil
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "result-array",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: ResultArrayWorkflow, Name: "Parity_ResultArray"},
		},
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_ResultArray")
			if err != nil {
				return nil, err
			}
			var out []any
			if err := run.Get(ctx, &out); err != nil {
				return nil, err
			}
			return out, nil
		},
		Expected: []any{float64(1), "two", true},
	})
}
