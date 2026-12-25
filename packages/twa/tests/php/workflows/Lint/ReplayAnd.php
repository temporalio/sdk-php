<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayAnd
{
    #[WorkflowMethod]
    public function run()
    {
        Workflow::isReplaying() && Workflow::timer(1);
    }
}
