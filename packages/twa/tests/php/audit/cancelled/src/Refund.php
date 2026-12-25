<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Refund
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::timer(10);
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                try {
                    yield Workflow::executeActivity('refund', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
                } catch (ActivityFailure) {
                    yield Workflow::executeActivity('notifySupport', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
                }
            });
        }
    }
}
