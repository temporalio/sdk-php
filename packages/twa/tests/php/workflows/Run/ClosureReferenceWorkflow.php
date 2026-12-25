<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureReferenceWorkflow
{
    #[WorkflowMethod('ClosureReference')]
    public function run()
    {
        $count = 0;
        $add = function () use (&$count): int {
            $count++;

            return $count;
        };

        return yield from $this->call($add);
    }

    private function call(\Closure $add): \Generator
    {
        yield Workflow::timer(1);

        return $add();
    }
}
