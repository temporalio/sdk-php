<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayFlagWorkflow
{
    #[WorkflowMethod('ReplayFlag')]
    public function run()
    {
        $isReplay = Workflow::isReplaying();
        if (!$isReplay) {
            yield Workflow::timer(1);
        }
        if (Workflow::isReplaying()) {
            yield Workflow::timer(2);
        }

        return Workflow::getCurrentContext()->isReplaying() ? 'replay' : 'first';
    }
}
