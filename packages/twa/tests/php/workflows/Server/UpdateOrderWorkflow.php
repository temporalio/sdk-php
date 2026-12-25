<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UpdateOrderWorkflow
{
    private int $updates = 0;

    #[WorkflowMethod('UpdateOrder')]
    public function run()
    {
        yield Workflow::await(fn(): bool => $this->updates === 3);

        return $this->updates;
    }

    #[UpdateMethod]
    public function first(): void
    {
        $this->updates++;
    }

    #[UpdateMethod]
    public function second(): void
    {
        $this->updates++;
    }
}
