<?php

namespace Example;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UsesTwoDeclarations
{
    #[WorkflowMethod]
    public function run()
    {
        return new PlainTwice();
    }
}
