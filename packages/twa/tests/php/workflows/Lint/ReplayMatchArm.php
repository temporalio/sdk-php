<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayMatchArm
{
    #[WorkflowMethod]
    public function run()
    {
        return match (true) {
            Workflow::isReplaying() => 1,
            default => 2,
        };
    }
}
