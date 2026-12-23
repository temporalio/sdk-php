<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureKeptGeneratorWorkflow
{
    #[WorkflowMethod('ClosureKeptGenerator')]
    public function run()
    {
        $step = function () {
            yield Workflow::timer(1);

            return 5;
        };

        return yield from $this->call($step);
    }

    private function call(\Closure $step): \Generator
    {
        $generator = $step();

        return yield $generator;
    }
}
