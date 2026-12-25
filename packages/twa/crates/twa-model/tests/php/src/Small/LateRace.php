<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateRace
{
    private bool $isDone = false;

    #[WorkflowMethod]
    public function run()
    {
        $await = Workflow::await(fn() => $this->isDone);
        yield Promise::race([$await, Workflow::timer(1)]);
        yield Promise::race([$await, Workflow::timer(1)]);
        yield Workflow::timer(1);
    }

    #[SignalMethod]
    public function finish(): void
    {
        $this->isDone = true;
    }
}
