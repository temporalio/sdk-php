<?php

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class Forever
{
    #[WorkflowMethod]
    public function run()
    {
        $greeting = Workflow::newActivityStub(Greeting::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        while (true) {
            yield $greeting->greet('name');
        }
    }
}
