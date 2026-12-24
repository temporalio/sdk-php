<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StepObjectsWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        foreach ([new Step('reserve', 'release'), new Step('charge', 'refund')] as $step) {
            try {
                yield $activities->execute($step->activity);
            } catch (\Throwable) {
                yield $activities->execute($step->undo);
            }
        }

        return 'done';
    }
}
