<?php

declare(strict_types=1);

namespace App\Constructs;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class UnknownIterationWorkflow
{
    #[WorkflowMethod]
    public function run(mixed $execution): void
    {
        $options = ActivityOptions::new()->withStartToCloseTimeout(5);
        foreach ($execution->steps() as $step) {
            Workflow::executeActivity('step', [$step], $options);
        }
    }
}
