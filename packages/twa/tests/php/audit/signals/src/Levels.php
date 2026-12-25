<?php

declare(strict_types=1);

namespace Example\Signals;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Levels
{
    private bool $picked = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->picked);

        return 1;
    }

    #[SignalMethod]
    public function pick(Level $first, Level $second, Level $third): void
    {
        $this->picked = true;
    }
}
