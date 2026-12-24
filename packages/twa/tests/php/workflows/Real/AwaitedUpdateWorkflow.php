<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AwaitedUpdateWorkflow
{
    private int $running = 0;

    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Shop::activities()->deploy();
            yield Workflow::await(fn() => $this->running === 0);
        } catch (\Throwable $failure) {
            yield Workflow::await(fn() => $this->running === 0);
            throw $failure;
        }
    }

    #[UpdateMethod]
    public function cancel()
    {
        $this->running++;
        try {
            yield Shop::activities()->report('cancel');
        } finally {
            $this->running--;
        }
    }
}
