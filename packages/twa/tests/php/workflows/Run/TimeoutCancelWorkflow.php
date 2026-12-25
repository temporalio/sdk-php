<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimeoutCancelWorkflow
{
    #[WorkflowMethod('TimeoutCancel')]
    public function run()
    {
        return yield Workflow::awaitWithTimeout(0, fn() => false);
    }
}
