<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CoalesceWorkflow
{
    #[WorkflowMethod('Coalesce')]
    public function run()
    {
        $items = [1, 2, 3];
        $first = \array_shift($items) ?? \array_shift($items);

        return [$first, $items];
    }
}
