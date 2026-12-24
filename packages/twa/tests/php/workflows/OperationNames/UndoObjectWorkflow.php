<?php

declare(strict_types=1);

namespace App\OperationNames;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UndoObjectWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $undo = new Undo();
        try {
            yield $activities->execute('reserve');
            $undo->add('release');
            yield $activities->execute('charge');
            $undo->add('refund');
            yield $activities->execute('ship');
        } catch (\Throwable) {
            foreach ($undo->names() as $name) {
                yield $activities->execute($name);
            }
        }

        return 'done';
    }
}
