<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Dormant
{
    private int $stage = 1;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity('wait', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        if ($this->stage === 2) {
            yield Workflow::executeActivity('wake', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
