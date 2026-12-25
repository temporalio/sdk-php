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
final class StaleLockWorkflow
{
    private Mutex $mutex;
    private int $stock = 10;
    private bool $isPaid = false;

    /** @var array<string, \stdClass> */
    private array $lines = [];

    public function __construct()
    {
        $this->mutex = new Mutex();
    }

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(60);

        return $this->stock;
    }

    #[UpdateMethod]
    public function change(string $name, int $quantity)
    {
        $line = $this->lines[$name];
        $removed = $this->removed($line, $quantity);

        return yield Workflow::runLocked($this->mutex, function () use ($line, $quantity, $removed) {
            yield Workflow::timer($removed);
            $line->quantity = $quantity;
        });
    }

    #[SignalMethod]
    public function take(int $units)
    {
        $before = $this->stock;
        $left = $before - $units;
        yield $this->mutex->lock();
        yield Workflow::timer(1);
        $this->stock = $left;
        $this->mutex->unlock();
    }

    #[SignalMethod]
    public function pay()
    {
        if ($this->isPaid) {
            return;
        }
        yield Workflow::runLocked($this->mutex, function () {
            yield Workflow::timer(1);
            $this->isPaid = true;
        });
    }

    private function removed(\stdClass $line, int $quantity): int
    {
        return $line->quantity - $quantity;
    }

    #[SignalMethod]
    public function add(string $name)
    {
        $this->lines[$name] = new \stdClass();
    }
}
