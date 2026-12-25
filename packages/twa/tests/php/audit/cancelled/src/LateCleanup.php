<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LateCleanup
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        try {
            while (true) {
                yield Workflow::timer(1);
            }
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () use ($options) {
                while (!yield Workflow::executeActivity('isClosed', [], $options, 'bool')) {
                    yield Workflow::timer(1);
                }
            });
            yield Workflow::executeActivity('refund', [], $options, 'void');
        }
    }
}
