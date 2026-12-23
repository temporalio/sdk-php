<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CallableOfBuiltInWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        \register_shutdown_function(fn() => Workflow::timer(1));

        return 'done';
    }
}
