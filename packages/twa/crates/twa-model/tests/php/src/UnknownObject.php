<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownObject
{
    #[WorkflowMethod]
    public function run()
    {
        $answer = yield Workflow::executeActivity('answer');
        $answer->count = 5;

        return $answer->count;
    }
}
