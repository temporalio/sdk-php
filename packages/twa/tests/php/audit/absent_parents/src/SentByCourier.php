<?php

declare(strict_types=1);

namespace Example\Absent;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class SentByCourier
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $courier = new Courier();
        if ($courier->send() === 1) {
            yield $activities->execute('notify');
        }

        return 'done';
    }
}
