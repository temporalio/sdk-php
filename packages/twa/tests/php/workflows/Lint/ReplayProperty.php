<?php

declare(strict_types=1);

namespace App\Lint;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class ReplayProperty
{
    private int $count = 0;

    #[WorkflowMethod]
    public function run()
    {
        if (Workflow::isReplaying()) {
            $this->count = 2;
        }
    }
}
