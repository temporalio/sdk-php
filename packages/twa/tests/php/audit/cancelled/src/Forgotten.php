<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Forgotten
{
    private bool $isPaid = false;

    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::timer(10);
        } catch (CanceledFailure) {
            if ($this->isPaid) {
                yield Workflow::asyncDetached(static function () {
                    yield Workflow::executeActivity('refund', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
                });
            }
        }
    }
}
