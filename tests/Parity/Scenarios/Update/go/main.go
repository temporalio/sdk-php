package main

import (
	"context"
	"errors"
	"fmt"
	"time"

	"go.temporal.io/sdk/client"
	"go.temporal.io/sdk/workflow"

	gorunner "github.com/temporalio/sdk-php/parity/Runner/go-runner"
)

const target = 3

func UpdateWorkflow(ctx workflow.Context) (int, error) {
	total := 0
	err := workflow.SetUpdateHandlerWithOptions(ctx, "add", func(ctx workflow.Context, value int) (int, error) {
		total += value
		return total, nil
	}, workflow.UpdateHandlerOptions{
		Validator: func(ctx workflow.Context, value int) error {
			if value <= 0 {
				return errors.New("value must be positive")
			}
			return nil
		},
	})
	if err != nil {
		return 0, err
	}
	if err := workflow.Await(ctx, func() bool { return total >= target }); err != nil {
		return 0, err
	}
	return total, nil
}

func update(ctx context.Context, c client.Client, workflowID, runID, updateID string, value int) (int, error) {
	handle, err := c.UpdateWorkflow(ctx, client.UpdateWorkflowOptions{
		WorkflowID:   workflowID,
		RunID:        runID,
		UpdateID:     updateID,
		UpdateName:   "add",
		Args:         []any{value},
		WaitForStage: client.WorkflowUpdateStageCompleted,
	})
	if err != nil {
		return 0, err
	}
	var out int
	err = handle.Get(ctx, &out)
	return out, err
}

func main() {
	gorunner.Run(gorunner.RunArgs{
		Slug:             "update",
		DefaultNamespace: "parity",
		DefaultTaskQueue: "parity-go-task-queue",
		Workflows: []gorunner.Registration{
			{Fn: UpdateWorkflow, Name: "Parity_Update"},
		},
		Driver: func(ctx context.Context, c client.Client, workflowID, taskQueue string) (any, error) {
			run, err := c.ExecuteWorkflow(ctx, client.StartWorkflowOptions{
				ID:        workflowID,
				TaskQueue: taskQueue,
			}, "Parity_Update")
			if err != nil {
				return nil, err
			}
			time.Sleep(200 * time.Millisecond)
			if _, err := update(ctx, c, workflowID, run.GetRunID(), "add-rejected", -1); err == nil {
				return nil, errors.New("expected the validator to reject the update")
			}
			first, err := update(ctx, c, workflowID, run.GetRunID(), "add-1", 1)
			if err != nil {
				return nil, err
			}
			second, err := update(ctx, c, workflowID, run.GetRunID(), "add-2", 2)
			if err != nil {
				return nil, err
			}
			var result int
			if err := run.Get(ctx, &result); err != nil {
				return nil, err
			}
			return fmt.Sprintf("%d,%d,%d", first, second, result), nil
		},
		Expected: "1,3,3",
	})
}
