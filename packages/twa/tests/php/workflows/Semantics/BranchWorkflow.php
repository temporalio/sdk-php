<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class BranchWorkflow
{
    #[WorkflowMethod('Branch')]
    public function run()
    {
        $items = [1, 2, 3];
        $value = 0;
        $skipped = \count($items) === 0 && ($value = 5) === 5;
        $taken = \count($items) === 3 ? \array_pop($items) : \array_shift($items);

        return [$skipped, $value, $taken, $items];
    }
}
