<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SleepingWorkflow
{
    #[WorkflowMethod('Sleeping')]
    public function run(): string
    {
        \usleep(6_000_000);

        return 'awake';
    }
}
