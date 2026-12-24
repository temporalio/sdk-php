<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowCancellationType;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonedChildWorkflow
{
    #[WorkflowMethod('AbandonedChild')]
    public function run()
    {
                $options = ChildWorkflowOptions::new()->withChildWorkflowCancellationType(ChildWorkflowCancellationType::Abandon);

                return yield Workflow::newUntypedChildWorkflowStub('Child', $options)->execute();
    }
}
