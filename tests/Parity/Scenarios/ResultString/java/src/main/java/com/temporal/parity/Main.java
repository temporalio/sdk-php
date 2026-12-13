package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;

public final class Main {

    @WorkflowInterface
    public interface ResultStringWorkflow {
        @WorkflowMethod(name = "Parity_ResultString")
        String run();
    }

    public static final class ResultStringWorkflowImpl implements ResultStringWorkflow {
        @Override
        public String run() {
            return "Hello, Temporal!";
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "result-string", "parity", "parity-java-task-queue",
            ResultStringWorkflow.class,
            new Class<?>[]{ResultStringWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> stub.run(),
            "Hello, Temporal!");
    }

    private Main() {}
}
