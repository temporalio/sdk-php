<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class GuardedStepWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Shop::activities();

        return yield from $this->guarded(fn(): \Generator => yield $activities->deploy());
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
