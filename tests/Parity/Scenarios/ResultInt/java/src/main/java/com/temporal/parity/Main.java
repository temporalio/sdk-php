package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;

public final class Main {

    @WorkflowInterface
    public interface ResultIntWorkflow {
        @WorkflowMethod(name = "Parity_ResultInt")
        int run();
    }

    public static final class ResultIntWorkflowImpl implements ResultIntWorkflow {
        @Override
        public int run() {
            return 42;
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "result-int", "parity", "parity-java-task-queue",
            ResultIntWorkflow.class,
            new Class<?>[]{ResultIntWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> stub.run(),
            42);
    }

    private Main() {}
}
