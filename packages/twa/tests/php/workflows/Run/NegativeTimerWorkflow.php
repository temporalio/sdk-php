<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NegativeTimerWorkflow
{
    #[WorkflowMethod('NegativeTimer')]
    public function run()
    {
        yield Workflow::timer(-1);
    }
}
