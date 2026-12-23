<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownWorkflowIdWorkflow
{
    #[WorkflowMethod]
    public function run($x)
    {
        yield Workflow::newUntypedChildWorkflowStub('Kid', ChildWorkflowOptions::new()->withWorkflowId($x))->execute();

        return 'done';
    }
}
