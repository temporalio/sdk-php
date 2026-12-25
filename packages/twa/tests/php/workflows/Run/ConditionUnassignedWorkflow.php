<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConditionUnassignedWorkflow
{
    private bool $ready;

    #[WorkflowMethod('ConditionUnassigned')]
    public function run()
    {
        yield Workflow::await(fn() => $this->ready);

        return 'ready';
    }

    #[SignalMethod]
    public function go(): void
    {
        $this->ready = true;
    }
}
