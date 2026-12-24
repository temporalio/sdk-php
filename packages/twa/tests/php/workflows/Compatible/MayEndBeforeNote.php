<?php

declare(strict_types=1);

namespace App\Compatible;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MayEndBeforeNote
{
    private int $count = 0;

    #[WorkflowMethod('Example')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->count !== 5);
    }

    #[SignalMethod]
    public function note()
    {
        if (Workflow::now()->getTimestamp() > 5) {
            yield Workflow::executeActivity('ship', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        }
        $this->count = 1;
    }
}
