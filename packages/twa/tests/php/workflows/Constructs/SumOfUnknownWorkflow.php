<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SumOfUnknownWorkflow
{
    #[WorkflowMethod('SumOfUnknown')]
    public function run(int $count)
    {
        return [\array_sum([$count, 1.5]), \array_sum([$count, '2']), \array_sum([$count, 2])];
    }
}
