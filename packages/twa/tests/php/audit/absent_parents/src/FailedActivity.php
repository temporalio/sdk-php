<?php

declare(strict_types=1);

namespace Example\Absent;

use Acme\PayException;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class FailedActivity
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            yield $activities->execute('charge');
        } catch (PayException) {
            yield $activities->execute('notify');
        }

        return 'done';
    }
}
