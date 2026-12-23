<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayTimerWorkflow
{
    #[WorkflowMethod('ReplayTimer')]
    public function run(): \Generator
    {
        if (Workflow::isReplaying()) {
            Workflow::getLogger()->info('replay');
        } else {
            yield Workflow::timer(1);
        }
    }
}
