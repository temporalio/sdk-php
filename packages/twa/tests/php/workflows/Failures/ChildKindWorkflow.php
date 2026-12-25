<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ApplicationFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Exception\Failure\NexusOperationFailure;
use Temporal\Exception\Failure\TerminatedFailure;
use Temporal\Exception\Failure\TimeoutFailure;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildKindWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ShipmentWorkflow::class, ChildWorkflowOptions::new()->withWorkflowRunTimeout(60));
        try {
            return yield $child->run();
        } catch (ChildWorkflowFailure $error) {
            $cause = $error->getPrevious();

            return $error->getWorkflowType() . ' ' . match (true) {
                $cause instanceof ApplicationFailure => 'application',
                $cause instanceof ActivityFailure => 'activity',
                $cause instanceof ChildWorkflowFailure => 'child',
                $cause instanceof NexusOperationFailure => 'nexus',
                $cause instanceof TimeoutFailure => 'timeout',
                $cause instanceof TerminatedFailure => 'terminated',
                $cause instanceof CanceledFailure => 'canceled',
            };
        }
    }
}
