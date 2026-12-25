<?php

declare(strict_types=1);

namespace App\Limits;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LongTimerWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(10000000000000000);
    }
}
