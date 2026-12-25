<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TwoAwaits
{
    private bool $isDone = false;

    #[WorkflowMethod]
    public function run()
    {
        $first = Workflow::await(fn() => $this->isDone);
        $second = Workflow::await(fn() => $this->isDone);
        yield Workflow::timer(1);
        yield Promise::all([$first, $second]);
    }

    #[SignalMethod]
    public function finish(): void
    {
        $this->isDone = true;
    }
}
