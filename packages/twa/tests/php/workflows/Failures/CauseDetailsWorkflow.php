<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CauseDetailsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ShipmentWorkflow::class);
        try {
            return yield $child->run();
        } catch (ChildWorkflowFailure $error) {
            $rest = [$error->getExecution(), $error->getNamespace(), $error->getRetryState(), $error->getInitiatedEventId(), $error->getStartedEventId()];
            $cause = $error->getPrevious();
            if ($cause instanceof CanceledFailure) {
                return $cause->getDetails()->count() > 0 ? 'canceled with details' : 'canceled';
            }

            return 'other';
        }
    }
}
