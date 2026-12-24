<?php

declare(strict_types=1);

namespace App\Constructs;

use App\ChildWorkflow;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ChildSignalBeforeStartWorkflow
{
    #[WorkflowMethod('ChildSignalBeforeStart')]
    public function run()
    {
        yield Workflow::newChildWorkflowStub(ChildWorkflow::class)->unblock('go');
    }
}
