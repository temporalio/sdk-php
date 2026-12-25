<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QuietChildWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ShipmentWorkflow::class);
        try {
            return yield $child->run();
        } catch (ChildWorkflowFailure $error) {
            $failure = $error->getPrevious();

            return $failure instanceof ActivityFailure ? 'bad' : 'other';
        }
    }
}
