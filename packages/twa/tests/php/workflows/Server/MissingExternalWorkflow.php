<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class MissingExternalWorkflow
{
    #[WorkflowMethod('Lab_MissingExternal')]
    public function run()
    {
        $external = Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('missing-workflow'));
        try {
            yield $external->signal('note');

            return 'signalled';
        } catch (ApplicationFailure $failure) {
            return $failure->isNonRetryable() ? 'final' : 'failed';
        }
    }
}
