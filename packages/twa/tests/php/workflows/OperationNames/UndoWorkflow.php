<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UndoWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $undo = [];
        try {
            yield $activities->execute('reserve');
            $undo[] = 'release';
            yield $activities->execute('charge');
            $undo[] = 'refund';
            yield $activities->execute('ship');
        } catch (\Throwable) {
            foreach ($undo as $name) {
                yield $activities->execute($name);
            }
        }

        return 'done';
    }
}
