<?php

declare(strict_types=1);

namespace App\Server;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CancelledParentWorkflow
{
    #[WorkflowMethod('Lab_CancelledParent')]
    public function run()
    {
        $child = Workflow::newUntypedChildWorkflowStub('Lab_StubbornChild');
        try {
            return yield $child->execute();
        } catch (CanceledFailure) {
            return 'CanceledFailure';
        } catch (ChildWorkflowFailure) {
            return 'ChildWorkflowFailure';
        }
    }
}
