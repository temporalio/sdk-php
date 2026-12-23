<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Workflow;
use Temporal\Workflow\UpdateMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class PendingHandlerWorkflow
{
    private bool $isReady = false;

    #[WorkflowMethod('PendingHandler')]
    public function run()
    {
        yield Workflow::await(fn() => $this->isReady && Workflow::allHandlersFinished());

        return 'done';
    }

    #[UpdateMethod]
    public function prepare()
    {
        $this->isReady = true;

        return Workflow::timer(1);
    }
}
