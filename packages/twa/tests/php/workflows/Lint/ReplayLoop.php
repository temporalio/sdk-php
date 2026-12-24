<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayLoop
{
    #[WorkflowMethod]
    public function run()
    {
        while (!Workflow::isReplaying()) {
            yield Workflow::timer(1);
        }
    }
}
