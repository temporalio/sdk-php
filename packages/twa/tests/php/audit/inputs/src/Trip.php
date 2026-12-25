<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Trip
{
    #[WorkflowMethod]
    public function run(Choice $choice)
    {
        yield Workflow::executeActivity('reserve', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        if ($choice->flag === Flag::AfterAll) {
            yield Workflow::executeActivity('release', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
