<?php

declare(strict_types=1);

namespace Example\Signals;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Limits
{
    private bool $high = false;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->high);

        return 1;
    }

    #[SignalMethod]
    public function set(int $value): void
    {
        if ($value >= 7) {
            $this->high = true;
        }
    }
}
