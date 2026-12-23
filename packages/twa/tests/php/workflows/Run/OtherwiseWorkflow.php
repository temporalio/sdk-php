<?php

declare(strict_types=1);

namespace App\Run;

use Temporal\Activity\ActivityOptions;
use Temporal\Workflow;
use Temporal\Workflow\WorkflowInterface;
use Temporal\Workflow\WorkflowMethod;

#[WorkflowInterface]
final class OtherwiseWorkflow
{
    #[WorkflowMethod]
    public function run(): \Generator
    {
        $activity = Workflow::executeActivity('a', [], ActivityOptions::new()->withStartToCloseTimeout(5), 'int');

        return yield $activity->otherwise(fn($error) => 7);
    }
}
