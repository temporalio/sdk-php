<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Subscription
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            while (true) {
                yield Workflow::timer(10);
                yield Workflow::executeActivity('charge', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            }
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                yield Workflow::executeActivity('sayGoodbye', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            });
        }
    }
}
