<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UntypedDiscardedWorkflow
{
    #[WorkflowMethod('UntypedDiscarded')]
    public function run()
    {
        $stub = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        yield $stub->execute('lookup', []);

        return 'done';
    }
}
