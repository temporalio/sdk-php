<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class YieldedArrayWorkflow
{
    #[WorkflowMethod('YieldedArray')]
    public function run()
    {
        $timers = [Workflow::timer(2), Workflow::timer(1)];
        $none = yield from $timers;
        yield from [Workflow::timer(3), Workflow::timer(4)];

        return $none;
    }
}
