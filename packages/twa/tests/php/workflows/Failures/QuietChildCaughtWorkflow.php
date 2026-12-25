<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Exception\Failure\TemporalFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class QuietChildCaughtWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ShipmentWorkflow::class);
        try {
            try {
                return yield $child->run();
            } catch (ChildWorkflowFailure $error) {
                throw $error->getPrevious();
            }
        } catch (ActivityFailure $failure) {
            return 'bad';
        } catch (TemporalFailure) {
            return 'other';
        }
    }
}
