<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LoopWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        foreach (['reserve', 'charge'] as $name) {
            yield $activities->execute($name);
        }

        return 'done';
    }
}
