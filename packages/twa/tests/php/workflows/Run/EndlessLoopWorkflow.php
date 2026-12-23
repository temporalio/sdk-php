<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class EndlessLoopWorkflow
{
    private int $turns = 0;

    #[WorkflowMethod('EndlessLoop')]
    public function run(): int
    {
        while ($this->turns >= 0) {
            $this->turns++;
        }

        return $this->turns;
    }
}
