<?php

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Exception\Failure\ActivityFailure;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class CaughtFailure
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $greeting = Workflow::newActivityStub(Greeting::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        try {
            return yield $greeting->greet($name);
        } catch (ActivityFailure $failure) {
            return yield $greeting->apologize($name);
        }
    }
}
