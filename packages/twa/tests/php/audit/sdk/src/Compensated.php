<?php

declare(strict_types=1);

namespace Example\Sdk;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\Saga;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Compensated
{
    #[WorkflowMethod]
    public function run()
    {
        $activities = Workflow::newUntypedActivityStub(ActivityOptions::new()->withStartToCloseTimeout(5));
        $saga = new Saga();
        try {
            yield $activities->execute('reserve');
            $saga->addCompensation(static fn() => $activities->execute('release'));
            yield $activities->execute('charge');
        } catch (\Throwable $failure) {
            yield $saga->compensate();

            throw $failure;
        }

        return 'done';
    }
}
