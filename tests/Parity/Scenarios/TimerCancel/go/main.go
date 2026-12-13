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

func TimerCancelWorkflow(ctx workflow.Context) (string, error) {
	timerCtx, cancel := workflow.WithCancel(ctx)
	longTimer := workflow.NewTimer(timerCtx, 10*time.Second)
	if err := workflow.Sleep(ctx, time.Second); err != nil {
		return "", err
	}
	cancel()
	var canceled *temporal.CanceledError
	if err := longTimer.Get(ctx, nil); errors.As(err, &canceled) {
		return "canceled", nil
	}
	return "fired", nil
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "timer-cancel",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: TimerCancelWorkflow, Name: "Parity_TimerCancel"},
		},
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_TimerCancel")
			if err != nil {
				return nil, err
			}
			var out string
			if err := run.Get(ctx, &out); err != nil {
				return nil, err
			}
			return out, nil
		},
		Expected: "canceled",
	})
}
