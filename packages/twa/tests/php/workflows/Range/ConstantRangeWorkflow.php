<?php

declare(strict_types=1);

namespace App\Range;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ConstantRangeWorkflow
{
    #[WorkflowMethod]
    public function run(int $step)
    {
        return 2147483647 + 1 + $step;
    }
}
