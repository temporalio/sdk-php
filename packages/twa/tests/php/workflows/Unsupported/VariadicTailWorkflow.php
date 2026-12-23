<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class VariadicTailWorkflow
{
    #[WorkflowMethod]
    public function run(string $name, int ...$values)
    {
        return [$name, $values];
    }
}
