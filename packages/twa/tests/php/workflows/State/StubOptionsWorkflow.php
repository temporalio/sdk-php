<?php

declare(strict_types=1);

namespace App\State;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StubOptionsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activity = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $child = Workflow::newUntypedChildWorkflowStub('Child');
        $options = [$activity->getOptions()->taskQueue, $child->getOptions()->taskQueue];
        yield $activity->execute('a');

        return $options;
    }
}
