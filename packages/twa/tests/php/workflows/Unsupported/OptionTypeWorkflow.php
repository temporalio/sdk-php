<?php

declare(strict_types=1);

namespace App\Unsupported;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OptionTypeWorkflow
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::executeActivity('job', [], ActivityOptions::new()->withTaskQueue(null)->withSummary(null));
    }
}
