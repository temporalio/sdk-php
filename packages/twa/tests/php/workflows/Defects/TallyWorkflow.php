<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Activity\ActivityOptions;
use Temporal\Internal\Workflow\ActivityProxy;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TallyWorkflow
{
    private int $total = 0;
    private array $totals = [0, 0];
    private int $index = 0;
    private ActivityProxy|Counter $counter;

    public function __construct()
    {
        $this->counter = Workflow::newActivityStub(Counter::class, ActivityOptions::new()->withStartToCloseTimeout(5));
    }

    #[WorkflowMethod]
    public function run(): \Generator
    {
        $this->total += yield $this->counter->count();
        $this->totals[$this->index] += yield $this->counter->count();
        $sum = 1;
        $sum += ($sum = yield $this->counter->count());

        return [$this->total, $this->totals, $sum];
    }

    #[SignalMethod]
    public function add(int $amount): void
    {
        $this->total += $amount;
        $this->index = 1;
        $this->totals = [10, 20];
    }
}
