<?php

declare(strict_types=1);

namespace App\Waits;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class YieldedAwaitWorkflow
{
    private bool $isReady = false;

    #[WorkflowMethod]
    public function run()
    {
        $isReady = Workflow::await(fn() => $this->isReady, fn() => false);
        yield Promise::any([$isReady, Workflow::timer(5)]);
        yield Workflow::awaitWithTimeout(5, fn() => $this->isReady, fn() => false);

        return 'done';
    }

    #[SignalMethod]
    public function ready(): void
    {
        $this->isReady = true;
    }
}
