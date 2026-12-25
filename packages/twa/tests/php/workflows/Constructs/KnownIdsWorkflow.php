<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\ChildWorkflowOptions;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class KnownIdsWorkflow
{
    #[WorkflowMethod('KnownIds')]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5)->withActivityId('greet');
        yield Workflow::newActivityStub(HelloActivities::class, $options)->compose('Ann');

        return yield Workflow::newUntypedChildWorkflowStub('Child', ChildWorkflowOptions::new()->withWorkflowId('west'))->execute([], 'string');
    }
}
