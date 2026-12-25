<?php

declare(strict_types=1);

namespace App\Products;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class YieldedMutexWorkflow
{
    private Mutex $setup;
    private array $values = [];

    public function __construct()
    {
        $this->setup = new Mutex();
        $this->setup->tryLock();
    }

    #[WorkflowMethod('YieldedMutex')]
    public function run()
    {
        yield Workflow::executeActivity('prepare', [], ActivityOptions::new()->withStartToCloseTimeout(5));
        $this->setup->unlock();
        $this->values[] = yield $this->setup;
        yield Workflow::await(fn(): bool => \count($this->values) === 2);

        return $this->values;
    }

    #[SignalMethod]
    public function add()
    {
        $this->values[] = yield $this->setup;
    }
}
