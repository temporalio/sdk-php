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
final class StuckSubscription
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            while (true) {
                yield Workflow::timer(10);
                try {
                    yield Workflow::executeActivity('charge', [], ActivityOptions::new()->withScheduleToCloseTimeout(60), 'void');
                } catch (ActivityFailure) {
                    yield Workflow::await(static fn() => false);
                }
            }
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                yield Workflow::executeActivity('sayGoodbye', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            });
        }
    }
}
