<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayArgumentVariable
{
    #[WorkflowMethod]
    public function run()
    {
        $seconds = Workflow::isReplaying() ? 1 : 2;
        yield Workflow::timer($seconds);
    }
}
