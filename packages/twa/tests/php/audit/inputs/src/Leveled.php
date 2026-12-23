<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Leveled
{
    #[WorkflowMethod]
    public function run(Level $level)
    {
        if ($level === Level::Three) {
            yield Workflow::executeActivity('raise', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
