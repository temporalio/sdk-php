package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.client.UpdateOptions;
import io.temporal.client.WorkflowClient;
import io.temporal.client.WorkflowStub;
import io.temporal.client.WorkflowUpdateException;
import io.temporal.client.WorkflowUpdateStage;
import io.temporal.workflow.UpdateMethod;
import io.temporal.workflow.UpdateValidatorMethod;
import io.temporal.workflow.Workflow;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;

public final class Main {

    private static final int TARGET = 3;

    @WorkflowInterface
    public interface UpdateWorkflow {
        @WorkflowMethod(name = "Parity_Update")
        int run();

        @UpdateMethod(name = "add")
        int add(int value);

        @UpdateValidatorMethod(updateName = "add")
        void validateAdd(int value);
    }

    public static final class UpdateWorkflowImpl implements UpdateWorkflow {
        private int total = 0;

        @Override
        public int run() {
            Workflow.await(() -> total >= TARGET);
            return total;
        }

        @Override
        public int add(int value) {
            total += value;
            return total;
        }

        @Override
        public void validateAdd(int value) {
            if (value <= 0) {
                throw new IllegalArgumentException("value must be positive");
            }
        }
    }

    private static int update(WorkflowStub stub, String updateId, int value) {
        return stub.startUpdate(
                UpdateOptions.newBuilder(Integer.class)
                    .setUpdateName("add")
                    .setUpdateId(updateId)
                    .setWaitForStage(WorkflowUpdateStage.COMPLETED)
                    .build(),
                value)
            .getResult();
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "update", "parity", "parity-java-task-queue",
            UpdateWorkflow.class,
            new Class<?>[]{UpdateWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> {
                WorkflowClient.start(stub::run);
                Thread.sleep(200);
                WorkflowStub untyped = WorkflowStub.fromTyped(stub);
                try {
                    update(untyped, "add-rejected", -1);
                    throw new IllegalStateException("expected the validator to reject the update");
                } catch (WorkflowUpdateException expected) {
                }
                int first = update(untyped, "add-1", 1);
                int second = update(untyped, "add-2", 2);
                int result = untyped.getResult(Integer.class);
                return first + "," + second + "," + result;
            },
            "1,3,3");
    }

    private Main() {}
}
