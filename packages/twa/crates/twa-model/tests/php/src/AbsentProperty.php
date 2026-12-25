<?php

namespace Example;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbsentProperty
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);

        return $this->absent->call();
    }
}
