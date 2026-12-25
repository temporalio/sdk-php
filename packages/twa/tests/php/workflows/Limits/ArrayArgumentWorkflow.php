<?php

declare(strict_types=1);

namespace App\Limits;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ArrayArgumentWorkflow
{
    #[WorkflowMethod]
    public function run(array $values)
    {
        return $values;
    }
}
