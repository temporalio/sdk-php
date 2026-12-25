<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MixedConditionsWorkflow
{
    private bool $ready = false;
    private Mutex $busy;

    public function __construct()
    {
        $this->busy = new Mutex();
        $this->busy->tryLock();
    }

    #[WorkflowMethod('MixedConditions')]
    public function run()
    {
        $step = Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');
        $first = yield Workflow::await(fn(): bool => $this->ready, $this->busy, $step);
        $inTime = yield Workflow::awaitWithTimeout(3, $this->busy);
        $second = yield Workflow::await($this->busy);

        return [$first, $inTime, $second];
    }

    #[SignalMethod]
    public function ready(): void
    {
        $this->ready = true;
    }

    #[SignalMethod]
    public function release(): void
    {
        $this->busy->unlock();
    }
}
