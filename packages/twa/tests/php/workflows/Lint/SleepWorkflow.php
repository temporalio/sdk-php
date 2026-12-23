<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SleepWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        sleep(1);
        \usleep(10);

        yield Workflow::timer(1);
    }
}
