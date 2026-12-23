<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownActivityIdWorkflow
{
    #[WorkflowMethod]
    public function run($x)
    {
        yield Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5)->withActivityId($x))->execute('send');

        return 'done';
    }
}
