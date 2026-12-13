package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.client.WorkflowClient;
import io.temporal.client.WorkflowFailedException;
import io.temporal.client.WorkflowStub;
import io.temporal.failure.CanceledFailure;
import io.temporal.workflow.Workflow;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;

public final class Main {

    @WorkflowInterface
    public interface WorkflowCancelWorkflow {
        @WorkflowMethod(name = "Parity_WorkflowCancel")
        String run();
    }

    public static final class WorkflowCancelWorkflowImpl implements WorkflowCancelWorkflow {
        @Override
        public String run() {
            Workflow.await(() -> false);
            return "completed";
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "workflow-cancel", "parity", "parity-java-task-queue",
            WorkflowCancelWorkflow.class,
            new Class<?>[]{WorkflowCancelWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> {
                WorkflowClient.start(stub::run);
                Thread.sleep(200);
                WorkflowStub untyped = WorkflowStub.fromTyped(stub);
                untyped.cancel();
                try {
                    untyped.getResult(String.class);
                } catch (WorkflowFailedException e) {
                    if (e.getCause() instanceof CanceledFailure) {
                        return "canceled";
                    }
                    throw e;
                }
                throw new IllegalStateException("expected the workflow to be canceled");
            },
            "canceled");
    }

    private Main() {}
}
