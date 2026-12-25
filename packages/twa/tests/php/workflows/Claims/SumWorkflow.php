<?php

declare(strict_types=1);

namespace App\Claims;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SumWorkflow
{
    private int $sum = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->sum === 3);
    }

    #[SignalMethod]
    public function add(int $number): void
    {
        $this->sum += $number;
    }
}
