<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentActivityWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $stub = Workflow::newActivityStub(AbsentActivities::class, ActivityOptions::new()->withStartToCloseTimeout(5));

        return yield $stub->greet('Ann');
    }
}
