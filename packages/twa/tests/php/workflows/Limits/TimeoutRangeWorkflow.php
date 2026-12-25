<?php

declare(strict_types=1);

namespace App\Limits;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimeoutRangeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::awaitWithTimeout(3000000000, fn () => false);
    }
}
