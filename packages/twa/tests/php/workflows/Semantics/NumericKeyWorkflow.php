<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NumericKeyWorkflow
{
    #[WorkflowMethod('NumericKey')]
    public function run(string $name)
    {
        return [$name => 1];
    }
}
