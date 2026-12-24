<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReferencedStepWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield from $this->guarded($this->deploy(...));
    }

    private function guarded(callable $step): \Generator
    {
        try {
            return yield from $step();
        } catch (\Throwable) {
            return 'failed';
        }
    }

    private function deploy(): \Generator
    {
        return yield Shop::activities()->deploy();
    }
}
