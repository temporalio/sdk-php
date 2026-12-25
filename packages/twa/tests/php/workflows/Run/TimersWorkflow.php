<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class TimersWorkflow
{
    #[WorkflowMethod]
    public function run(int $count): \Generator
    {
        for ($i = 0; $i < $count; ++$i) {
            yield Workflow::timer(1);
        }

        return $i;
    }
}
