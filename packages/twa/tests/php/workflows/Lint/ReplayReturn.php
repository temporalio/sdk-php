<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayReturn
{
    #[WorkflowMethod]
    public function run()
    {
        if (Workflow::isReplaying()) {
            return 1;
        }
        return 2;
    }
}
