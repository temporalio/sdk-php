package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;
import java.util.List;

public final class Main {

    @WorkflowInterface
    public interface ResultArrayWorkflow {
        @WorkflowMethod(name = "Parity_ResultArray")
        List<Object> run();
    }

    public static final class ResultArrayWorkflowImpl implements ResultArrayWorkflow {
        @Override
        public List<Object> run() {
            return List.of(1, "two", true);
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "result-array", "parity", "parity-java-task-queue",
            ResultArrayWorkflow.class,
            new Class<?>[]{ResultArrayWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> stub.run(),
            List.of(1, "two", true));
    }

    private Main() {}
}
