<?php

declare(strict_types=1);

namespace App\Game;

use Temporal\Promise;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnfinishedRoundWorkflow
{
    private bool $isDue = true;
    private Mutex $lock;

    public function __construct()
    {
        $this->lock = new Mutex();
        $this->lock->tryLock();
    }

    #[SignalMethod]
    public function stop(): void
    {
        $this->lock->unlock();
    }

    #[WorkflowMethod]
    public function run()
    {
        $stock = Stock::activities();
        $lock = $this->lock;
        do {
            yield Workflow::await(fn(): bool => $this->isDue, $lock);
            $this->isDue = false;
            if (!$lock->isLocked()) {
                return;
            }
            $waits = [$stock->count(1), $stock->count(2)];
            yield Workflow::await(Promise::all($waits), $lock);
        } while (!Workflow::getInfo()->shouldContinueAsNew);
        yield Workflow::continueAsNew('UnfinishedRoundWorkflow');
    }
}
