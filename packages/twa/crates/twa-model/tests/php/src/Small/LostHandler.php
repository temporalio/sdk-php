<?php

declare(strict_types=1);

namespace Example\Small;

use React\Promise\Deferred;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LostHandler
{
    #[WorkflowMethod]
    public function run()
    {
        try {
            yield Workflow::timer(1);
        } catch (CanceledFailure) {
        }
        yield Workflow::asyncDetached(function () {
            yield Workflow::timer(1);
            yield Workflow::timer(1);
        });
    }

    #[SignalMethod]
    public function hang()
    {
        try {
            yield (new Deferred())->promise();
        } catch (CanceledFailure) {
        }
        yield (new Deferred())->promise();
    }
}
