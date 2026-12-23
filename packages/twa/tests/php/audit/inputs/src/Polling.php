<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Polling
{
    #[WorkflowMethod]
    public function run()
    {
        $status = yield Workflow::executeActivity('poll', [], ActivityOptions::new()->withStartToCloseTimeout(10), Status::class);
        if (!$status->ready) {
            yield Workflow::executeActivity('ship', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
