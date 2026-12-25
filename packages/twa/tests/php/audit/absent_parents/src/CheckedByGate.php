<?php

declare(strict_types=1);

namespace Example\Absent;

use Acme\Gate;
use Acme\PayException;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CheckedByGate
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            Gate::check(5);
        } catch (PayException) {
            yield $activities->execute('notify');
        }

        return 'done';
    }
}
