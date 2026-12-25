<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MayStopAfterAlpha
{
    private int $count = 0;

    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::executeActivity('alpha', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
        if (Workflow::now()->getTimestamp() > 5) {
            intdiv(1, $this->count);
        }
        yield Workflow::executeActivity('gamma', [1], ActivityOptions::new()->withStartToCloseTimeout(10), 'int');
    }
}
