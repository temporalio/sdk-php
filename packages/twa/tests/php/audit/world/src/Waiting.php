<?php

declare(strict_types=1);

namespace Example\World;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Waiting
{
    private bool $done = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->done);

        return 1;
    }

    #[SignalMethod]
    public function finish(bool $done): void
    {
        $this->done = $done;
    }
}
