<?php

declare(strict_types=1);

namespace App\Real;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class NamedChildWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        $class = yield Shop::activities()->deploy();
        yield Workflow::newUntypedChildWorkflowStub($class)->execute();
    }
}
