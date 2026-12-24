<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NestedStepWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();

        return yield from $this->repeated(fn(): \Generator => yield $activities->deploy());
    }

    private function repeated(callable $step): \Generator
    {
        yield from $this->guarded($step);

        return yield from $this->guarded($step);
    }

    private function guarded(callable $step): \Generator
    {
        try {
            return yield from $step();
        } catch (\Throwable) {
            return 'failed';
        }
    }
}
