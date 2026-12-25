<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledExternalWorkflow
{
    #[WorkflowMethod('CancelledExternal')]
    public function run()
    {
        return yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('receiver'))->signal('external');
    }
}
