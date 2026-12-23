<?php

declare(strict_types=1);

namespace Example\Messages;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Stuck
{
    private int $votes = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->votes < 0);

        return 1;
    }

    #[SignalMethod]
    public function vote(): void
    {
        ++$this->votes;
    }
}
