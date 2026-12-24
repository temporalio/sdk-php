<?php

declare(strict_types=1);

namespace App\Options;

use Temporal\Exception\MarshallerException;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowCancellationType;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RefusedChildCancellationWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $requested = Workflow::newUntypedChildWorkflowStub(
            'Child',
            ChildWorkflowOptions::new()->withChildWorkflowCancellationType(ChildWorkflowCancellationType::WaitCancellationRequested),
        );
        try {
            yield $requested->start();
        } catch (MarshallerException $e) {
            yield Workflow::timer(1);
        }

        return yield Workflow::newUntypedChildWorkflowStub(
            'Child',
            ChildWorkflowOptions::new()->withChildWorkflowCancellationType(ChildWorkflowCancellationType::Abandon),
        )->execute();
    }
}
