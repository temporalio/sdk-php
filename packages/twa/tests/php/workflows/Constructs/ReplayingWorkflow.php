<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayingWorkflow
{
    #[WorkflowMethod('Replaying')]
    public function run()
    {
        $isReplay = Workflow::isReplaying();
        yield Workflow::timer(1);
        if (!Workflow::isReplaying()) {
            Workflow::getLogger()->info('first');
        }

        return [$isReplay, Workflow::isReplaying()];
    }
}
