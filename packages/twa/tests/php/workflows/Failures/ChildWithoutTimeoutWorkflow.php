<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildWithoutTimeoutWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ShipmentWorkflow::class);
        try {
            return yield $child->run();
        } catch (ChildWorkflowFailure $error) {
            return $error->getPrevious() instanceof TimeoutFailure ? 'timeout' : 'other';
        }
    }
}
