<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TypedUpdateWorkflow
{
    private int $total = 0;

    #[WorkflowMethod]
    public function run(): \Generator
    {
        yield Workflow::timer(1);

        return $this->total;
    }

    #[UpdateMethod]
    public function add(int $amount): int
    {
        $this->total += $amount;

        return $this->total;
    }
}
