<?php

declare(strict_types=1);

namespace App\Signal;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ExternalSignalWorkflow
{
    #[WorkflowMethod('ExternalSignal')]
    public function run(string $target)
    {
        $stub = Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution($target));
        yield $stub->signal('wake', ['now']);

        return 'sent';
    }
}
