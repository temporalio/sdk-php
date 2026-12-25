<?php

declare(strict_types=1);

namespace Example\Small;

use Temporal\Workflow;
use Temporal\Workflow\HandlerUnfinishedPolicy;
use Temporal\Workflow\SignalMethod;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class AbandonedNote
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer(1);
        yield Workflow::timer(1);
        yield Workflow::timer(1);
    }

    #[SignalMethod('note', HandlerUnfinishedPolicy::Abandon)]
    public function note()
    {
        yield Workflow::timer(1);
    }
}
