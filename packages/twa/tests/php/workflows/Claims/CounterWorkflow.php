<?php

declare(strict_types=1);

namespace App\Claims;

use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CounterWorkflow
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::await(fn() => $this->count >= 4);
    }

    #[SignalMethod]
    public function add(): void
    {
        $this->count++;
    }
}
