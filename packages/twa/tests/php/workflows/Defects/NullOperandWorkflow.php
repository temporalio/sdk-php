<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NullOperandWorkflow
{
    #[WorkflowMethod]
    public function run(array $items)
    {
        yield Workflow::timer(1);
        $first = $items[0];

        return [$first + 1, $first * 3, $first < -1, $first > 0];
    }
}
