<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DroppedAwait
{
    private bool $isReady = false;

    #[WorkflowMethod]
    public function run()
    {
        Workflow::await(fn() => $this->isReady);

        return 'done';
    }

    #[SignalMethod]
    public function ready(): void
    {
        $this->isReady = true;
    }
}
