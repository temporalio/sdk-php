<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayResult
{
    #[WorkflowMethod]
    public function run()
    {
        return Workflow::isReplaying();
    }
}
