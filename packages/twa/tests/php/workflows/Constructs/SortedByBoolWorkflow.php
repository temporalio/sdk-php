<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SortedByBoolWorkflow
{
    #[WorkflowMethod('SortedByBool')]
    public function run(array $items)
    {
        yield Workflow::timer(1);
        usort($items, fn(int $left, int $right) => $left % 10 > $right % 10);

        return $items;
    }
}
