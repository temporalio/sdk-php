<?php

declare(strict_types=1);

namespace Example\Cancelled;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ClosedSubscription
{
    private bool $isClosed = false;

    #[WorkflowMethod]
    public function run()
    {
        try {
            while (true) {
                yield Workflow::timer(10);
                if ($this->isClosed) {
                    yield Workflow::await(static fn() => false);
                }
                yield Workflow::executeActivity('charge', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            }
        } catch (CanceledFailure) {
            yield Workflow::asyncDetached(static function () {
                yield Workflow::executeActivity('sayGoodbye', [], ActivityOptions::new()->withStartToCloseTimeout(10), 'void');
            });
        }
    }

    #[SignalMethod]
    public function close(): void
    {
        $this->isClosed = true;
    }
}
