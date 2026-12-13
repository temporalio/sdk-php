package com.temporal.parity;

import com.temporal.parity.runner.ParityRunner;
import io.temporal.failure.CanceledFailure;
import io.temporal.workflow.CancellationScope;
import io.temporal.workflow.Promise;
import io.temporal.workflow.Workflow;
import io.temporal.workflow.WorkflowInterface;
import io.temporal.workflow.WorkflowMethod;
import java.time.Duration;
import java.util.concurrent.atomic.AtomicReference;

public final class Main {

    @WorkflowInterface
    public interface TimerCancelWorkflow {
        @WorkflowMethod(name = "Parity_TimerCancel")
        String run();
    }

    public static final class TimerCancelWorkflowImpl implements TimerCancelWorkflow {
        @Override
        public String run() {
            AtomicReference<Promise<Void>> longTimer = new AtomicReference<>();
            CancellationScope scope = Workflow.newCancellationScope(
                () -> longTimer.set(Workflow.newTimer(Duration.ofSeconds(10))));
            scope.run();
            Workflow.sleep(Duration.ofSeconds(1));
            scope.cancel();
            try {
                longTimer.get().get();
            } catch (CanceledFailure e) {
                return "canceled";
            }
            return "fired";
        }
    }

    public static void main(String[] args) throws Exception {
        ParityRunner.run(args, "timer-cancel", "parity", "parity-java-task-queue",
            TimerCancelWorkflow.class,
            new Class<?>[]{TimerCancelWorkflowImpl.class},
            new Object[]{},
            (client, stub) -> stub.run(),
            "canceled");
    }

    private Main() {}
}
