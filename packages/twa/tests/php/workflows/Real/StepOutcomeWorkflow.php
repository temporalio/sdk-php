<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StepOutcomeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return yield from $this->answer(static fn() => Shop::activities()->deploy());
    }

    private function answer(callable $step): \Generator
    {
        $outcome = $step();

        return $outcome instanceof \Generator ? yield from $outcome : yield $outcome;
    }
}
