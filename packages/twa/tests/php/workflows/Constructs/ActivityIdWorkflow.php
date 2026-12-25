<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ActivityIdWorkflow
{
    #[WorkflowMethod('ActivityId')]
    public function run(string $name)
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5)->withActivityId('greet-' . $name);

        return yield Workflow::newActivityStub(HelloActivities::class, $options)->compose($name);
    }
}
