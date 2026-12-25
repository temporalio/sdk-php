<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class DefaultArgumentsWorkflow
{
    #[WorkflowMethod('DefaultArguments')]
    public function f(string $name, int $n = 3, ?string $note = null)
    {
        return [$name, $n, $note];
    }
}
