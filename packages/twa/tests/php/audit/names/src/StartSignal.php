<?php

declare(strict_types=1);

namespace Example\Names;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowExecution;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class StartSignal
{
    #[WorkflowMethod]
    public function run(string $name)
    {
        yield Workflow::newUntypedExternalWorkflowStub(new WorkflowExecution('other'))->signal($name);

        return 'done';
    }
}
