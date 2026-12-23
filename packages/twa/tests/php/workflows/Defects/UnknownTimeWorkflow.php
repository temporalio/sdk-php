<?php

declare(strict_types=1);

namespace App\Defects;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownTimeWorkflow
{
    private int $time = 0;

    #[WorkflowMethod]
    public function run()
    {
        $this->time = Workflow::now()->getTimestamp();
        yield Workflow::timer(1);

        return 1;
    }
}
