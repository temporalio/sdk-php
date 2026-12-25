<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayStoredValue
{
    private bool $replays = false;

    #[WorkflowMethod]
    public function run()
    {
        $this->replays = Workflow::isReplaying();
    }
}
