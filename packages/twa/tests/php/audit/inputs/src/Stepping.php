<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Stepping
{
    #[WorkflowMethod]
    public function run(int $step)
    {
        for ($offset = 0; $offset < 1; $offset += $step) {
            yield Workflow::executeActivity('process', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
