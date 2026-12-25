<?php

declare(strict_types=1);

namespace App\Waits;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DroppedTimeoutWorkflow
{
    private bool $isReady = false;

    #[WorkflowMethod]
    public function run()
    {
        Workflow::awaitWithTimeout(5, fn() => $this->isReady);

        return 'done';
    }

    #[SignalMethod]
    public function ready(): void
    {
        $this->isReady = true;
    }
}
