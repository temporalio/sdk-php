<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayLogWorkflow
{
    #[WorkflowMethod('ReplayLog')]
    public function run(string $name): \Generator
    {
        yield Workflow::timer(1);
        if (!Workflow::isReplaying()) {
            Workflow::getLogger()->info(sprintf('timer done for %s', $name));
        }
        yield Workflow::timer(1);

        return 'done';
    }
}
