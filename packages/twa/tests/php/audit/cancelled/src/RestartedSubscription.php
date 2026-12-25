<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class RestartedSubscription
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            while (true) {
                yield Workflow::timer(10);
            }
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                while (true) {
                    yield Workflow::timer(20);
                }
            });
        }
    }
}
