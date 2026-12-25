<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ContinuedBatchWorkflow
{
    #[WorkflowMethod]
    public function run(int $remaining)
    {
        return yield from $this->process($remaining);
    }

    private function process(int $remaining): \Generator
    {
        if ($remaining > 1) {
            return yield $this->continued($remaining - 1);
        }

        return new BatchResult(1, true);
    }

    private function continued(int $remaining): mixed
    {
        return Workflow::newContinueAsNewStub(self::class)->run($remaining);
    }
}
