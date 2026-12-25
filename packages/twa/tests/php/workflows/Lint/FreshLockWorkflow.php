<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\Mutex;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FreshLockWorkflow
{
    private Mutex $mutex;
    private int $stock = 10;
    private int $rounds = 0;
    private bool $isDone = false;
    private array $reserved = [];

    /** @var array<string, \stdClass> */
    private array $lines = [];

    public function __construct()
    {
        $this->mutex = new Mutex();
    }

    #[WorkflowMethod]
    public function run()
    {
        $rounds = $this->rounds;
        yield Workflow::runLocked($this->mutex, function () use ($rounds) {
            yield Workflow::timer(1);
            $this->rounds = $rounds + 1;
        });

        return $this->rounds;
    }

    #[UpdateMethod]
    public function change(string $name, int $quantity, \stdClass $request)
    {
        $line = $this->lines[$name];
        $limit = $request->quantity;

        return yield Workflow::runLocked($this->mutex, function () use ($line, $quantity, $limit) {
            $removed = $line->quantity - $quantity;
            yield Workflow::timer($removed + $limit);
            $line->quantity = $quantity;
        });
    }

    #[SignalMethod]
    public function take(int $units)
    {
        yield $this->mutex->lock();
        $left = $this->stock - $units;
        yield Workflow::timer(1);
        $this->stock = $left;
        $this->mutex->unlock();
    }

    #[SignalMethod]
    public function end()
    {
        if ($this->isDone) {
            return;
        }
        yield Workflow::runLocked($this->mutex, function () {
            if ($this->isDone) {
                return;
            }
            yield Workflow::timer(1);
            $this->isDone = true;
        });
    }

    #[SignalMethod]
    public function reserve(string $name)
    {
        if (isset($this->reserved[$name])) {
            return;
        }
        $this->reserved[$name] = 'new';
        yield Workflow::runLocked($this->mutex, function () use ($name) {
            yield Workflow::timer(1);
            $this->reserved[$name] = 'done';
        });
    }
}
