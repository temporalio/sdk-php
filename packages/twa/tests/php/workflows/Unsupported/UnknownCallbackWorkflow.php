<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownCallbackWorkflow
{
    #[WorkflowMethod('UnknownCallback')]
    public function run(string $name)
    {
        return \call_user_func($name, 1);
    }
}
