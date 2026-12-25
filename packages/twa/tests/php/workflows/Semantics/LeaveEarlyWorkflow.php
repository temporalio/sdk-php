<?php

declare(strict_types=1);

namespace App\Semantics;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class LeaveEarlyWorkflow
{
    #[WorkflowMethod('LeaveEarly')]
    public function run(bool $leave)
    {
        if (!$leave) {
            return 'done';
        }
        Workflow::executeActivity('notify', [], ActivityOptions::new()->withStartToCloseTimeout(1), 'void');
        Workflow::executeActivity('archive', [], ActivityOptions::new()->withStartToCloseTimeout(1), 'void');

        return yield Workflow::continueAsNew('LeaveEarly', [false]);
    }
}
