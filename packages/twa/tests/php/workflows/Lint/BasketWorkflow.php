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
final class BasketWorkflow
{
    private Mutex $mutex;
    private Basket $basket;
    private bool $isClosed = false;

    public function __construct()
    {
        $this->mutex = new Mutex();
        $this->basket = new Basket();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->isClosed);

        return $this->basket->items;
    }

    #[UpdateMethod]
    public function validate(int $items)
    {
        $seen = $this->basket->items;
        yield $this->mutex->lock();
        try {
            $left = $this->basket->items - $items;
            if ($left < 0) {
                throw new ApplicationFailure("The basket had {$seen}", 'NoMedia', true);
            }
            yield Workflow::timer(1);
            $this->basket->items = $left;
        } finally {
            $this->mutex->unlock();
        }

        return $left;
    }

    #[UpdateMethod]
    public function spend(int $items)
    {
        if (!$this->basket->has($items) || $this->basket->items === 0) {
            throw new ApplicationFailure('No media', 'NoMedia', true);
        }

        return yield Workflow::runLocked($this->mutex, function () use ($items) {
            if (!$this->basket->has($items)) {
                throw new ApplicationFailure('No media', 'NoMedia', true);
            }
            yield Workflow::timer(1);
            $this->basket->items -= $items;

            return $this->basket->items;
        });
    }

    #[SignalMethod]
    public function close(): void
    {
        $this->isClosed = true;
    }
}
