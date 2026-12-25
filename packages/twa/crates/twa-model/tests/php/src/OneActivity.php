<?php

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OneActivity
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        $greeting = Workflow::newActivityStub(Greeting::class, ActivityOptions::new()->withStartToCloseTimeout(10));

        return yield $greeting->greet($name);
    }
}
