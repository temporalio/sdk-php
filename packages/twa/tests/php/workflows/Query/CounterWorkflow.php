<?php

declare(strict_types=1);

namespace App\Query;

use Temporal\Workflow;
use Temporal\Workflow\QueryMethod;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CounterWorkflow
{
    private int $count = 0;

    #[WorkflowMethod('Counter')]
    public function run(): \Generator
    {
        yield Workflow::await(fn(): bool => $this->count === 2);

        return $this->count;
    }

    #[SignalMethod]
    public function add(): void
    {
        ++$this->count;
    }

    #[QueryMethod('count')]
    public function count(): int
    {
        return $this->count;
    }

    #[QueryMethod('plus')]
    public function plus(int $amount): int
    {
        return $this->count + $amount;
    }
}
