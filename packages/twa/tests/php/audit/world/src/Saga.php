<?php

declare(strict_types=1);

namespace Example\World;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Saga
{
    #[WorkflowMethod]
    public function run()
    {
        $trips = Workflow::newActivityStub(Trips::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        try {
            yield $trips->book();
        } catch (ActivityFailure $failure) {
            yield $trips->cancel();

            return 0;
        }

        return 1;
    }
}
