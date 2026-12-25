<?php

namespace Example;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EachName
{
    #[WorkflowMethod]
    public function run(array $names)
    {
        $greeting = Workflow::newActivityStub(Greeting::class, ActivityOptions::new()->withStartToCloseTimeout(10));
        $texts = [];
        foreach ($names as $name) {
            $texts[] = yield $greeting->greet($name);
        }

        return $texts;
    }
}
