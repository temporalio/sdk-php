<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConditionAssignedWorkflow
{
    private bool $ready;

    #[WorkflowMethod('ConditionAssigned')]
    public function run()
    {
        while (true) {
            $this->ready = false;
            if (yield Workflow::awaitWithTimeout(5, fn() => $this->ready)) {
                return 'ready';
            }

            return 'late';
        }
    }

    #[SignalMethod]
    public function go(): void
    {
        $this->ready = true;
    }
}
