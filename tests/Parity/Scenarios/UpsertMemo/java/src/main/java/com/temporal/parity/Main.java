package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.workflow.Workflow;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;
import java.time.Duration;
import java.util.Map;

public final class Main {

    @WorkflowInterface
    public interface UpsertMemoWorkflow {
        @WorkflowMethod(name = "Parity_UpsertMemo")
        String run();
    }

    public static final class UpsertMemoWorkflowImpl implements UpsertMemoWorkflow {
        @Override
        public String run() {
            Workflow.upsertMemo(Map.of("color", "blue"));
            Workflow.sleep(Duration.ofMillis(100));
            return "done";
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "upsert-memo", "parity", "parity-java-task-queue",
            UpsertMemoWorkflow.class,
            new Class<?>[]{UpsertMemoWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> stub.run(),
            "done");
    }

    private Main() {}
}
