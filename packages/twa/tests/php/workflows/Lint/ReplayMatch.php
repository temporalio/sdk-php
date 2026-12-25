<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayMatch
{
    #[WorkflowMethod]
    public function run()
    {
        return match (Workflow::isReplaying()) {
            true => 1,
            false => 2,
        };
    }
}
