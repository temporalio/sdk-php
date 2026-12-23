<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EmptyOperandWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $absent = null;

        return [\array_sum([]), \array_filter([]), $absent?->size];
    }
}
