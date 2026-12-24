<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DecrementWorkflow
{
    #[WorkflowMethod('Decrement')]
    public function run(?int $first, ?int $second)
    {
        return [$first--, --$first, $second--, --$second];
    }
}
