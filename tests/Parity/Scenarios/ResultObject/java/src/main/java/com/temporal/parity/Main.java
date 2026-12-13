package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;
import java.util.List;

public final class Main {

    public record Result(boolean active, int count, String name, double ratio, List<String> tags) {}

    @WorkflowInterface
    public interface ResultObjectWorkflow {
        @WorkflowMethod(name = "Parity_ResultObject")
        Result run();
    }

    public static final class ResultObjectWorkflowImpl implements ResultObjectWorkflow {
        @Override
        public Result run() {
            return new Result(true, 3, "temporal", 0.5, List.of("a", "b"));
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "result-object", "parity", "parity-java-task-queue",
            ResultObjectWorkflow.class,
            new Class<?>[]{ResultObjectWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> stub.run(),
            new Result(true, 3, "temporal", 0.5, List.of("a", "b")));
    }

    private Main() {}
}
