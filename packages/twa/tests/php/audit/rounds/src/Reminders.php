<?php

declare(strict_types=1);

namespace Example\Rounds;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Reminders
{
    private bool $closed = false;

    #[WorkflowMethod]
    public function run(): \Generator
    {
        while (!$this->closed) {
            $short = Workflow::timer(60);
            $long = Workflow::timer(120);
            yield $short;
            yield Workflow::executeActivity('remind', [], ActivityOptions::new()->withStartToCloseTimeout(5));
            yield $long;
        }
    }

    #[SignalMethod]
    public function close(): void
    {
        $this->closed = true;
    }
}
