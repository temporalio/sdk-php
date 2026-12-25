<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnpackedTimerWorkflow
{
    #[WorkflowMethod('UnpackedTimer')]
    public function run()
    {
        $interval = [1];
        $interval[] = 2;
        yield Workflow::timer(...$interval);
    }
}
