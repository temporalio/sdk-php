<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimerResultWorkflow
{
    #[WorkflowMethod('TimerResult')]
    public function run()
    {
        return yield Workflow::timer(1);
    }
}
