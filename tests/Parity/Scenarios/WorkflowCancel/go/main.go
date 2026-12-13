package main

import (
	"context"
	"errors"
	"time"

	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/temporal"
	"go.temporal.io/sdk/workflow"

	gorunner "github.com/temporalio/sdk-php/parity/Runner/go-runner"
)

func WorkflowCancelWorkflow(ctx workflow.Context) (string, error) {
	if err := workflow.Await(ctx, func() bool { return false }); err != nil {
		return "", err
	}
	return "completed", nil
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "workflow-cancel",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: WorkflowCancelWorkflow, Name: "Parity_WorkflowCancel"},
		},
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_WorkflowCancel")
			if err != nil {
				return nil, err
			}
			time.Sleep(200 * time.Millisecond)
			if err := c.CancelWorkflow(ctx, workflowID, run.GetRunID()); err != nil {
				return nil, err
			}
			var canceled *temporal.CanceledError
			if err := run.Get(ctx, nil); !errors.As(err, &canceled) {
				return nil, errors.New("expected the workflow to be canceled")
			}
			return "canceled", nil
		},
		Expected: "canceled",
	})
}
