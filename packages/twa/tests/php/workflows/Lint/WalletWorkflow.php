<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class WalletWorkflow
{
    private Mutex $mutex;
    private Wallet $wallet;
    private bool $isClosed = false;

    public function __construct()
    {
        $this->mutex = new Mutex();
        $this->wallet = new Wallet();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->isClosed);

        return $this->wallet->cents;
    }

    #[UpdateMethod]
    public function withdraw(int $cents)
    {
        $seen = $this->wallet->cents;
        yield $this->mutex->lock();
        try {
            $left = $this->wallet->cents - $cents;
            if ($left < 0) {
                throw new ApplicationFailure("The wallet had {$seen}", 'NoMoney', true);
            }
            yield Workflow::timer(1);
            $this->wallet->cents = $left;
        } finally {
            $this->mutex->unlock();
        }

        return $left;
    }

    #[UpdateMethod]
    public function spend(int $cents)
    {
        if (!$this->wallet->has($cents) || $this->wallet->cents === 0) {
            throw new ApplicationFailure('No money', 'NoMoney', true);
        }

        return yield Workflow::runLocked($this->mutex, function () use ($cents) {
            if (!$this->wallet->has($cents)) {
                throw new ApplicationFailure('No money', 'NoMoney', true);
            }
            yield Workflow::timer(1);
            $this->wallet->cents -= $cents;

            return $this->wallet->cents;
        });
    }

    #[SignalMethod]
    public function close(): void
    {
        $this->isClosed = true;
    }
}
