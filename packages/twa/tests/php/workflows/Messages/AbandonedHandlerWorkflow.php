<?php

declare(strict_types=1);

namespace App\Messages;

use Temporal\Workflow;
use Temporal\Workflow\HandlerUnfinishedPolicy;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonedHandlerWorkflow
{
    private bool $isStarted = false;

    #[Workflow\SignalMethod('note', HandlerUnfinishedPolicy::Abandon)]
    public function note()
    {
        $this->isStarted = true;
        yield Workflow::timer(10);
    }

    #[Workflow\UpdateMethod(unfinishedPolicy: HandlerUnfinishedPolicy::Abandon)]
    public function save()
    {
        $this->isStarted = true;
        yield Workflow::timer(10);
    }

    #[Workflow\SignalMethod('close')]
    public function close()
    {
        $this->isStarted = true;
        yield Workflow::timer(10);
    }

    #[WorkflowMethod('AbandonedHandler')]
    public function run()
    {
        yield Workflow::await(fn() => $this->isStarted);

        return Workflow::allHandlersFinished();
    }
}
