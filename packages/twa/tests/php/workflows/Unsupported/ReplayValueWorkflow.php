<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayValueWorkflow
{
    #[WorkflowMethod('ReplayValue')]
    public function run()
    {
        $replaying = Workflow::isReplaying();

        return $replaying;
    }
}
