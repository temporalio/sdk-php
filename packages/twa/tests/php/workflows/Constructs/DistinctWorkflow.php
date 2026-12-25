<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DistinctWorkflow
{
    #[WorkflowMethod('Distinct')]
    public function run(array $names, array $numbers)
    {
        $distinct = \array_unique($names);
        $isDistinct = \count($distinct) === \count($names);
        $distinct[] = 'last';

        return [$distinct, $isDistinct, \array_unique($numbers), \array_unique([])];
    }
}
