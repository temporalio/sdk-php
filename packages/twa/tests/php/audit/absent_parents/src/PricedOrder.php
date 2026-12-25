<?php

declare(strict_types=1);

namespace Example\Absent;

use Acme\Priced;
use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PricedOrder
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $order = new Order();
        if ($order instanceof Priced) {
            yield $activities->execute('notify');
        }

        return 'done';
    }
}
