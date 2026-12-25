<?php

declare(strict_types=1);

namespace App\AfterCancel;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SwallowedCancellationWorkflow
{
    private bool $isReady = false;

    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::timer(5);
        } catch (\Throwable) {
        }
        yield Workflow::await(fn() => $this->isReady);

        return 'done';
    }

    #[SignalMethod]
    public function ready(): void
    {
        $this->isReady = true;
    }
}
