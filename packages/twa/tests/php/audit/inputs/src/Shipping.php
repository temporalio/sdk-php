<?php

declare(strict_types=1);

namespace Example\Inputs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Shipping
{
    #[WorkflowMethod]
    public function run(Order $order)
    {
        yield Workflow::executeActivity('pack', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        if (!$order->rush) {
            yield Workflow::executeActivity('expedite', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
        }
    }
}
