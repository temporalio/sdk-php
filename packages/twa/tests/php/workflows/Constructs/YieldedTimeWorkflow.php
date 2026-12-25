<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class YieldedTimeWorkflow
{
    #[WorkflowMethod('YieldedTime')]
    public function run()
    {
                $time = yield Workflow::now();
                yield Workflow::timer(1);

                return $time !== null;
    }
}
