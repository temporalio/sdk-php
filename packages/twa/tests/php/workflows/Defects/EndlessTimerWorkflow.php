<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EndlessTimerWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        while (true) {
            yield Workflow::timer(1);
        }
    }
}
