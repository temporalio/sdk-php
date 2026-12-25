<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class HandleInDataWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        return [Workflow::now(), Workflow::timer(1)];
    }
}
