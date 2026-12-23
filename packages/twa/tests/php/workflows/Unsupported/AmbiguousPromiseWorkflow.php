<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

final class CancelLike
{
    public function cancel(): string
    {
        return 'a';
    }
}

#[WorkflowInterface]
final class AmbiguousPromiseWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $target = new CancelLike();
        $target->cancel();
        $target = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5))->execute('b');
        $target->cancel();

        return 'done';
    }
}
