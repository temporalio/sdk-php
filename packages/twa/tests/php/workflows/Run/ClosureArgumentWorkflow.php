<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureArgumentWorkflow
{
    #[WorkflowMethod('ClosureArgument')]
    public function run(int $base)
    {
        $offset = 2;

        return yield from $this->apply(fn (int $value): int => $value + $base + $offset);
    }

    private function apply(\Closure $step): \Generator
    {
        yield Workflow::timer(1);

        return $step(3);
    }
}
