<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayErrorLog
{
    #[WorkflowMethod]
    public function run()
    {
        if (!Workflow::isReplaying()) {
            error_log('running');
        }
    }
}
