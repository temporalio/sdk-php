<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayArgumentHelper
{
    #[WorkflowMethod]
    public function run()
    {
        yield Workflow::timer((int) $this->replays());
    }

    private function replays(): bool
    {
        return Workflow::isReplaying();
    }
}
