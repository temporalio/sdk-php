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
final class TicketWorkflow
{
    private Mutex $mutex;
    private int $price = 0;
    private int $round = 0;
    private int $lastNumber = 0;
    private bool $isClosed = false;

    /** @var list<int> */
    private array $sold = [];

    public function __construct()
    {
        $this->mutex = new Mutex();
    }

    #[WorkflowMethod]
    public function run(int $price)
    {
        $this->price = $price;
        while (!$this->isClosed) {
            $round = $this->round + 1;
            yield Workflow::runLocked($this->mutex, function () use ($round) {
                yield Workflow::timer($round);
                $this->round = $round;
            });
        }

        return $this->sold;
    }

    #[UpdateMethod]
    public function buy(int $count)
    {
        $total = $this->price * $count;
        $number = ++$this->lastNumber;
        $position = \count($this->sold);

        yield Workflow::runLocked($this->mutex, function () use ($total, $number) {
            yield Workflow::timer($total);
            $this->sold[] = $number;
        });

        return "{$number} came after {$position}";
    }

    #[SignalMethod]
    public function close(): void
    {
        $this->isClosed = true;
    }
}
