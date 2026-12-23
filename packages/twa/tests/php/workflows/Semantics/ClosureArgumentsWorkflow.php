<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosureArgumentsWorkflow
{
    #[WorkflowMethod('ClosureArguments')]
    public function run()
    {
        $subtract = fn($left, $right = 4) => $left - $right;

        return [$subtract(right: 2, left: 9), $subtract(5)];
    }
}
