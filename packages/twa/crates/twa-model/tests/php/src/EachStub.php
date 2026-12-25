<?php

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EachStub
{
    #[WorkflowMethod]
    public function run()
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        $stubs = [Workflow::newActivityStub(Greeting::class, $options), Workflow::newActivityStub(Farewell::class, $options)];
        foreach ($stubs as $stub) {
            yield $stub->greet('name');
        }
    }
}
