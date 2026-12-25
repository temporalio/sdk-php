<?php

declare(strict_types=1);

namespace Example\Absent;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ThrownDeclined
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            throw new Declined('declined');
        } catch (\RuntimeException) {
            yield $activities->execute('notify');
        }

        return 'done';
    }
}
