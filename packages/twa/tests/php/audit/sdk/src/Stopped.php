<?php

declare(strict_types=1);

namespace Example\Sdk;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\CanceledFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Stopped
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        try {
            yield Workflow::timer(60);
        } catch (CanceledFailure $failure) {
            yield Workflow::asyncDetached(static fn() => yield $activities->execute('release'));

            throw $failure;
        }

        return 'done';
    }
}
