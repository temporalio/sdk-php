<?php

declare(strict_types=1);

namespace App\Range;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RangeWorkflow
{
    private int $total = 0;

    #[WorkflowMethod]
    public function run(int $start): \Generator
    {
        $this->total = $start;
        yield Workflow::await(fn() => $this->total !== $start);

        return $this->total * $this->total * $this->total;
    }

    #[SignalMethod]
    public function add(int $amount): void
    {
        $this->total += $amount;
    }
}
