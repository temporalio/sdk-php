<?php

declare(strict_types=1);

namespace App\Run;

use App\Dto\Priority;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EnumArgumentWorkflow
{
    #[WorkflowMethod('EnumArgument')]
    public function run(Priority $priority)
    {
        return $priority->value;
    }
}
