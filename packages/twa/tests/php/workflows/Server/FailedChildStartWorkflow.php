<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailedChildStartWorkflow
{
    #[WorkflowMethod('Lab_FailedChildStart')]
    public function run()
    {
        $child = Workflow::newUntypedChildWorkflowStub('Lab_QuickChild', ChildWorkflowOptions::new()->withWorkflowId('existing-child'));
        try {
            return yield $child->execute();
        } catch (ChildWorkflowFailure $failure) {
            return $failure->getPrevious()->isNonRetryable() ? 'final' : 'ChildWorkflowFailure';
        }
    }
}
