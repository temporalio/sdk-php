<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Late
{
    #[WorkflowMethod]
    public function run()
    {
        for ($i = 0; $i < 10; $i++) {
            yield Workflow::timer(10);
        }
        try {
            yield Workflow::timer(10);
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                yield Workflow::executeActivity('refund', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            });
        }
    }
}
