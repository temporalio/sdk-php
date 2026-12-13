package main

import (
	"context"

	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/workflow"

	gorunner "github.com/temporalio/sdk-php/parity/Runner/go-runner"
)

const expected = 42

func ResultIntWorkflow(ctx workflow.Context) (int, error) {
	return expected, nil
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "result-int",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: ResultIntWorkflow, Name: "Parity_ResultInt"},
		},
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_ResultInt")
			if err != nil {
				return nil, err
			}
			var out int
			if err := run.Get(ctx, &out); err != nil {
				return nil, err
			}
			return out, nil
		},
		Expected: expected,
	})
}
