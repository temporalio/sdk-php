<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Reviews
{
    private bool $done = false;

    #[WorkflowMethod]
    public function run(): \Generator
    {
        while (!yield Workflow::awaitWithTimeout(60, fn(): bool => $this->done)) {
            yield Workflow::executeActivity('remind', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        }
    }

    #[SignalMethod]
    public function finish(): void
    {
        $this->done = true;
    }
}
