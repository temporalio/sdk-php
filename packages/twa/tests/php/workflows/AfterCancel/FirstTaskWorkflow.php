<?php

declare(strict_types=1);

namespace App\AfterCancel;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FirstTaskWorkflow
{
    #[WorkflowMethod(name: 'AfterCancelFirstTask')]
    public function run(bool $waits)
    {
        if ($waits) {
            yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('work');
        }

        return 'done';
    }
}
