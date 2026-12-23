<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UntypedArgumentWorkflow
{
    #[WorkflowMethod('UntypedArgument')]
    public function f($x)
    {
        return $x;
    }
}
