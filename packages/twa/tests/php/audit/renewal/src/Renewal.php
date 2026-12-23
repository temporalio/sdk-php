<?php

declare(strict_types=1);

namespace Example\Renewal;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Renewal
{
    private bool $active = true;

    #[WorkflowMethod]
    public function run()
    {
        while ($this->active) {
            yield Workflow::executeActivity('charge', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
        yield Workflow::executeActivity('close', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
    }
}
