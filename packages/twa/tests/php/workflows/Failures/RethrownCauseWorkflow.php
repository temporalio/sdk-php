<?php

declare(strict_types=1);

namespace App\Failures;

use Temporal\Exception\Failure\ChildWorkflowFailure;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RethrownCauseWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $child = Workflow::newChildWorkflowStub(ShipmentWorkflow::class, ChildWorkflowOptions::new()->withWorkflowRunTimeout(60));
        try {
            return yield $child->run();
        } catch (ChildWorkflowFailure $error) {
            throw $error->getPrevious();
        }
    }
}
